import { useSyncExternalStore } from 'react';
import { createSleepClock } from '../hooks/sleepClock';
import type { AppError } from '../api/errors';
import type { Playback } from '../hooks/usePlayback';
import type { DocumentId, OpenedDocument, Sentence } from '../types/document';
import type { PlayerMessageKind } from '../utils/playerMessageText';
import { keepSame } from '../utils/sameData';
import { sleepInOtherBook } from '../utils/sleepTimer';
import { leftBehind, staysHeard } from './heardBookRules';
import type { Heard, HeardState, LeftBook } from './heardBookRules';
import { isHeldBy } from './holds';
import type { Hold } from './holds';
import { rememberHeardBook } from './heardBookMemory';
import type { LastSign, RememberedBook } from './heardBookMemory';

/** How a book begins without a press on Play here. */
interface BookStart {
  /** Null: at its own place. */
  sentenceId: number | null;
  /** With something of these in the way, after that. */
  waitsFor: readonly Hold[];
  /** Nobody asked for it, so a voice that is lost is not loaded for it. */
  isByItself: boolean;
}

/** The book in the player. Another `key` is another playback, which begins anew. */
export interface HeardBookInPlayer {
  key: number;
  document: OpenedDocument;
  /** Null: it waits for Play. */
  start: BookStart | null;
  /** It was read to its end before it came here (again), and stands there. */
  isFinished: boolean;
}

/** Another `id` is another message, also with the same words. */
export interface PlayerMessage { id: number; kind: PlayerMessageKind; }

/** The book that had to give way: "… waits at p. 265 · Go back to it". */
export interface WaitingBook {
  /** Another one is another message, also for the same book. */
  id: number;
  /** With its place. */
  document: OpenedDocument;
  /** The printed number of that place; null where nothing can be read. */
  pageLabel: string | null;
  /** What going back does. */
  playsAgain: boolean;
  isFinished: boolean;
}

/** ▶ was pressed at a book in the library, and its text is on its way. */
export interface ComingBook {
  documentId: DocumentId;
  /** `updating`: it is cleaned again first, which takes seconds. `failed`: told at the book until something is listened to. */
  phase: 'opening' | 'updating' | 'failed';
  error: AppError | null;
  /** Ends the loading. */
  giveUp: () => void;
}

interface PlayerState {
  /** The one that is heard: every place that is about sound, and the place in the book, means this one. */
  heard: HeardBookInPlayer | null;
  /** Of the heard book, as soon as it is in the player. */
  playback: Playback | null;
  /** The heard book was played since the app started, not only opened. Another one may have been in the player since. */
  wasPlayed: boolean;
  /** The one whose page is on the screen. */
  shown: OpenedDocument | null;
  /** The page was loaded again, and this book, which was heard before, is still on its way. */
  bringingBack: DocumentId | null;
  /** It is heard as soon as it is there. Until then the book before is read on. Whatever is listened to meanwhile takes its place. */
  coming: ComingBook | null;
  message: PlayerMessage | null;
  waiting: WaitingBook | null;
  /** The pointer or the keyboard's focus is on what the player tells: it doesn't go meanwhile. */
  isNewsHeld: boolean;
  /** Goes up when the reader wants to see the sentence that is read, wherever the text was scrolled to. */
  returns: number;
}

/** One player for the life of the page, outside React: it goes on whatever is on the screen. */
let state: PlayerState = { heard: null, playback: null, wasPlayed: false, shown: null, bringingBack: null, coming: null, message: null, waiting: null, isNewsHeld: false, returns: 0 };
let lastKey = 0;
let lastNewsId = 0;
/** One timer for the player: it isn't over with a book. */
export const sleepClock = createSleepClock();
/** Every book that was played since the app started. */
const playedBooks = new Set<DocumentId>();
/** The page was loaded again, and nobody has gone to another screen since: the book it shows is no new look at a book. */
let isScreenOfBefore = false;
/** This book was read when the page's process ended, and goes on as soon as it is there. Null as soon as somebody goes somewhere else. */
let goesOn: DocumentId | null = null;
const listeners = new Set<() => void>();

const change = (next: Partial<PlayerState>): void => {
  state = { ...state, ...next };
  listeners.forEach((listener) => listener());
};

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

/** `select` answers with something of the state, not with a new object: what stays the same draws nothing again. */
export const usePlayer = <Value,>(select: (player: PlayerState) => Value): Value => useSyncExternalStore(subscribe, () => select(state));

/** For what is drawn. A decision asks `playback.isWanted`, which is true from the press on Play on. */
const isListenedTo = ({ playback }: Pick<PlayerState, 'playback'>): boolean => playback?.status === 'playing' || playback?.status === 'preparing';

export const isSomebodyListening = (): boolean => isListenedTo(state);
/** Somebody listens to a book: it plays, or its audio is being prepared. */
export const useIsListening = (): boolean => usePlayer(isListenedTo);

/** The same, also while the reading waits for a note or a voice sample: a book is in use. */
const isBeingRead = (player: Pick<PlayerState, 'playback'>): boolean => isListenedTo(player) || (player.playback?.isWaiting() ?? false);
export const useIsBeingRead = (): boolean => usePlayer(isBeingRead);
/** This very book is: its removal ends the voice. */
export const useIsBookBeingRead = (documentId: DocumentId | null): boolean => usePlayer((player) => player.heard?.document.id === documentId && isBeingRead(player));

/** Null while this book isn't the one that is heard. */
export const usePlaybackOf = (documentId: DocumentId): Playback | null => usePlayer(({ heard, playback }) => (heard?.document.id === documentId ? playback : null));

/** The text of the heard book is at hand: its page needn't load it again. */
export const heardDocument = (documentId: DocumentId): OpenedDocument | null => (state.heard?.document.id === documentId ? state.heard.document : null);

/** The player holds a book, playing or not, and it isn't this one. */
export const isAnotherHeard = (documentId: DocumentId): boolean => state.heard !== null && state.heard.document.id !== documentId;

const heardState = ({ playback, heard }: PlayerState): HeardState => {
  if (playback === null) return heard?.start ? 'preparing' : 'paused';
  if (playback.isWaiting()) return 'waiting';
  if (playback.status === 'ended') return 'finished';
  return playback.status === 'paused' && playback.isWanted ? 'preparing' : playback.status;
};
const heardNow = (): Heard | null => state.heard && { documentId: state.heard.document.id, state: heardState(state), wasPlayed: state.wasPlayed };

/** The place moved on while the book was heard; the text on the screen was loaded before that. */
const withLastPlace = (book: OpenedDocument): OpenedDocument => {
  if (state.heard?.document.id !== book.id || state.playback === null) return book;
  const heardAt = state.playback.heardAt();
  return { ...book, lastSentenceId: state.playback.currentSentenceId, listenedAt: heardAt === null ? null : new Date(heardAt).toISOString() };
};

/** A book that was read again. Where it says the same as the one at hand nothing changes hands, or all of a long text would be drawn anew. */
const readAnew = (atHand: OpenedDocument, read: OpenedDocument): OpenedDocument =>
  ({ ...read, blocks: keepSame(atHand.blocks, read.blocks), toc: keepSame(atHand.toc, read.toc), pages: keepSame(atHand.pages, read.pages) });

/** The printed page the voice is at. */
export const heardPageLabel = ({ heard, playback }: Pick<PlayerState, 'heard' | 'playback'>): string | null => {
  const pageIndex = playback?.currentPageIndex ?? null;
  if (heard === null || pageIndex === null) return null;
  return heard.document.pages.find(({ index }) => index === pageIndex)?.label ?? String(pageIndex);
};

/** What was said about the book on the screen isn't true any more: another one is there, or this one is heard. */
const withoutThisBook = (message: PlayerMessage | null): PlayerMessage | null => (message?.kind === 'nothingIsRead' ? null : message);

const SLEEP_OFF: LastSign['sleep'] = { choice: 'off', playedMs: 0 };
/** What a page needs to know that comes after this one. The sentence that fades was the sleep timer's last: after it there is nothing to go on with. */
const signOf = (playback: Playback | null): LastSign => {
  const isLast = playback?.sleep.isLastSentence ?? false;
  return { at: Date.now(), isRead: (playback?.isWanted ?? false) && !isLast, sleep: isLast ? SLEEP_OFF : { choice: sleepClock.choice, playedMs: sleepClock.playedMs() } };
};

const hear = (read: OpenedDocument, { start = null, isFinished = false }: Partial<Pick<HeardBookInPlayer, 'start' | 'isFinished'>> = {}): void => {
  const { shown } = state;
  const document = shown?.id === read.id ? readAnew(shown, read) : read;
  const wasPlayed = playedBooks.has(document.id);
  lastKey += 1;
  const sleepChoice = sleepInOtherBook(sleepClock.choice, document.toc.length > 0);
  const isSleepOff = sleepChoice !== sleepClock.choice;
  if (isSleepOff) sleepClock.choose(sleepChoice);
  change({ heard: { key: lastKey, document, start, isFinished }, playback: null, wasPlayed, shown: shown?.id === document.id ? document : shown && withLastPlace(shown), bringingBack: null, message: withoutThisBook(state.message), waiting: state.waiting?.document.id === document.id ? null : state.waiting });
  if (isSleepOff) tellMessage('sleepOffNoChapters');
  rememberHeardBook({ documentId: document.id, wasPlayed, lastSign: signOf(null) });
};

/** What the heard book does now. From its playback alone, after each of its renders. */
export const tellPlayback = (key: number, playback: Playback): void => {
  if (state.heard?.key !== key) return;
  const { id } = state.heard.document;
  if (isBeingRead({ playback })) playedBooks.add(id);
  const wasPlayed = playedBooks.has(id);
  rememberHeardBook({ documentId: id, wasPlayed, lastSign: signOf(playback) });
  change({ playback, wasPlayed });
};

/** For the book of before, once: its own start if it goes on by itself. */
const startAfterEnd = (documentId: DocumentId): BookStart | null => {
  const isToGoOn = goesOn === documentId && state.coming === null;
  goesOn = null;
  return isToGoOn ? { sentenceId: null, waitsFor: ['note', 'sample'], isByItself: true } : null;
};

/** The page of this book is on the screen, until the returned function is called. The book is heard from now on, paused, unless somebody listens to another one. */
export const showBook = (document: OpenedDocument): (() => void) => {
  change({ shown: document });
  const isAsBefore = state.bringingBack !== null || (isScreenOfBefore && state.heard !== null);
  if (!isAsBefore && !staysHeard(heardNow(), document.id)) hear(document, { start: startAfterEnd(document.id) });
  return () => {
    if (state.shown?.id === document.id) change({ shown: null, message: withoutThisBook(state.message) });
  };
};

/** Nobody waits for the book any more that was on its way. */
export const dropComing = (): void => {
  if (state.coming === null) return;
  state.coming.giveUp();
  change({ coming: null });
};
export const tellComing = (coming: ComingBook): void => {
  dropComing();
  change({ coming });
};
/** The same press; there is something new to say about it. */
export const tellComingPhase = (phase: ComingBook['phase'], error: AppError | null = null): void => {
  if (state.coming !== null) change({ coming: { ...state.coming, phase, error } });
};
/** Its reason was read. */
export const forgetFailedStart = (): void => {
  if (state.coming?.phase === 'failed') change({ coming: null });
};

const takeOver = (document: OpenedDocument, sentenceId: number | null, waitsFor: readonly Hold[]): LeftBook | null => {
  dropComing();
  const { heard, playback } = state;
  if (heard?.document.id === document.id && playback !== null) {
    if (sentenceId === null) {
      if (!playback.isWanted) playback.begin(waitsFor.some(isHeldBy));
    } else if (playback.isWanted) {
      playback.moveTo({ kind: 'jump', sentenceId });
    } else {
      hear(withLastPlace(heard.document), { start: { sentenceId, waitsFor, isByItself: false } });
    }
    return null;
  }
  const left = leftBehind(heardNow());
  const waiting = heard === null || left === null ? null : { id: (lastNewsId += 1), document: withLastPlace(heard.document), pageLabel: heardPageLabel(state), playsAgain: left.playsAgain, isFinished: playback?.status === 'ended' };
  hear(document, { start: { sentenceId, waitsFor, isByItself: false } });
  change({ waiting });
  return left;
};

/** Nobody who presses Play over an open note wants to wait for it. */
const FOR_NOTHING: readonly Hold[] = [];

/** Somebody wants to hear this book: it plays from now on. Answers which one had to give way for it; `waiting` has it, too, with its place. */
export const listenTo = (document: OpenedDocument, sentenceId: number | null = null): LeftBook | null => takeOver(document, sentenceId, FOR_NOTHING);

/** The book that was on its way is there. Nobody presses anything now, so a note that was begun meanwhile comes first. */
export const hearComing = (document: OpenedDocument): void => {
  takeOver(document, null, ['note']);
};

export const dismissWaiting = (): void => change({ waiting: null });

/** The book that waits is heard again, and plays if it had played. */
export const goBackToWaiting = (): void => {
  if (state.waiting === null) return;
  dropComing();
  const { document, playsAgain, isFinished } = state.waiting;
  hear(document, { start: playsAgain ? { sentenceId: null, waitsFor: FOR_NOTHING, isByItself: false } : null, isFinished });
};

/** A finished book is read from its first sentence. */
export const startAgain = (): void => {
  if (state.playback?.status === 'ended') state.playback.play();
};

/** Takes the place of the message before. Whoever draws it takes it away after a while; `HeardBook` has it read out. */
export const tellMessage = (kind: PlayerMessageKind): void => change({ message: { id: (lastNewsId += 1), kind } });
export const dismissMessage = (id: number): void => {
  if (state.message?.id === id) change({ message: null });
};

/** There is something of the player to be shown: a message, the book that waits, or both. */
export const useHasNews = (): boolean => usePlayer(({ message, waiting }) => message !== null || waiting !== null);
export const holdNews = (isNewsHeld: boolean): void => change({ isNewsHeld });

/** A press on the name of the heard book: its page is on the screen, or is opened now, and shows the sentence that is read. */
export const returnToSentence = (): void => change({ returns: state.returns + 1 });

/** For the keys and buttons of every screen. False when no player is seen there: nobody begins a book that was only opened from the library. */
export const togglePlay = (): boolean => {
  const { heard, playback, wasPlayed, shown } = state;
  if (playback === null || !(wasPlayed || shown?.id === heard?.document.id)) return false;
  playback.togglePlay();
  return true;
};

/** "Try again" after the voice was lost: true if the reading had stopped for it. It goes on as soon as there is a voice; whoever has nothing to read loads it without that. */
export const goOnWithVoice = (): boolean => {
  if (state.playback?.failure?.reason !== 'noVoice') return false;
  state.playback.play();
  return true;
};

/** The sentence before or after, with the buttons of the small player. */
export const step = (by: 1 | -1): void => state.playback?.moveTo({ kind: 'step', by });

/** Something else needs the listener for a while. */
export const holdReading = (): void => state.playback?.wait();
export const goOnReading = (): void => state.playback?.goOn();

/** Stops the voice for good if this book is the one that is heard. Its place is saved then. */
export const stopHearing = async (documentId: DocumentId): Promise<void> => {
  if (state.waiting?.document.id === documentId) dismissWaiting();
  if (state.coming?.documentId === documentId) dropComing();
  if (state.bringingBack === documentId) broughtBack(null);
  if (state.heard?.document.id === documentId) {
    const { key } = state.heard;
    await state.playback?.stop();
    if (state.heard?.key !== key) return;
    sleepClock.choose('off');
    change({ heard: null, playback: null, wasPlayed: false });
    rememberHeardBook(null);
  }
  playedBooks.delete(documentId);
};

const inBoth = (documentId: DocumentId, renew: (book: OpenedDocument) => OpenedDocument): Partial<PlayerState> => {
  const { heard, shown, waiting } = state;
  return {
    waiting: waiting?.document.id === documentId ? { ...waiting, document: renew(waiting.document) } : waiting,
    heard: heard?.document.id === documentId ? { ...heard, document: renew(heard.document) } : heard,
    shown: shown?.id === documentId ? renew(shown) : shown,
  };
};

/** The heard and the shown book, once if they are the same. */
export const booksAtHand = (): ReadonlySet<DocumentId> => new Set([state.heard?.document.id, state.shown?.id].filter((id) => id !== undefined));

/** The player or the page has the text of this book, also while it waits for "Go back to it". */
export const hasTextOf = (documentId: DocumentId): boolean => booksAtHand().has(documentId) || state.waiting?.document.id === documentId;

/** A book at hand has this name now. */
export const renameBook = (documentId: DocumentId, title: string): void => change(inBoth(documentId, (book) => (book.title === title ? book : { ...book, title })));

const sentenceOf = (book: OpenedDocument, sentenceId: number | null): Sentence | undefined => {
  for (const block of book.blocks) {
    const sentence = block.sentences.find(({ id }) => id === sentenceId) ?? ('cue' in block && block.cue?.id === sentenceId ? block.cue : undefined);
    if (sentence) return sentence;
  }
  return undefined;
};
/** With its page: "Yes." stands on many. */
const isSameAt = (sentenceId: number | null, before: OpenedDocument, now: OpenedDocument): boolean => {
  const [sentence, next] = [sentenceOf(before, sentenceId), sentenceOf(now, sentenceId)];
  return sentence?.text === next?.text && sentence?.pageIndex === next?.pageIndex;
};

/** With the same text it stands where it stood: the last place may not have reached the server yet. */
const withNewText = (book: OpenedDocument, renewed: OpenedDocument): OpenedDocument => {
  const next = readAnew(book, renewed);
  return next.blocks === book.blocks ? { ...next, lastSentenceId: book.lastSentenceId, listenedAt: book.listenedAt } : next;
};

/** The text of a book was made again. The sentence that is read goes on if it is still there; else the reading goes on at the place the server moved. */
export const replaceText = (renewed: OpenedDocument): void => {
  const { heard, playback } = state;
  change(inBoth(renewed.id, (book) => withNewText(book, renewed)));
  if (heard === null || heard.document.id !== renewed.id) return;
  if (isSameAt(playback?.currentSentenceId ?? null, heard.document, renewed)) return;
  // What it waited for still holds it.
  const waitsFor: readonly Hold[] | null = playback?.isWanted ? FOR_NOTHING : playback?.isWaiting() ? ['note', 'sample'] : null;
  playback?.forgetPlace();
  hear(renewed, { start: waitsFor && { sentenceId: null, waitsFor, isByItself: false }, isFinished: playback?.status === 'ended' });
};

/** The page was loaded again. Until `broughtBack` is called no opened book is heard in place of the one before. */
export const bringBack = ({ documentId, wasPlayed, lastSign }: RememberedBook, { isOnItsWay, goesOn: isToGoOn }: { isOnItsWay: boolean; goesOn: boolean }): void => {
  if (wasPlayed) playedBooks.add(documentId);
  if (lastSign !== null) sleepClock.choose(lastSign.sleep.choice, lastSign.sleep.playedMs);
  isScreenOfBefore = true;
  goesOn = isToGoOn ? documentId : null;
  change({ bringingBack: isOnItsWay ? documentId : null });
};
/** Null: the book of before can't be opened any more. */
export const broughtBack = (document: OpenedDocument | null): void => {
  // Meanwhile another one was listened to, or this one was removed.
  if (state.bringingBack === null) return;
  change({ bringingBack: null });
  const next = document ?? state.shown;
  if (next === null) rememberHeardBook(null);
  else hear(next, { start: startAfterEnd(next.id) });
};
export const leaveScreenOfBefore = (): void => {
  isScreenOfBefore = false;
  goesOn = null;
};
