import { PREPARING_AUDIO, VOICE_STOPPED } from './playerStatus.ts';
import type { PlaybackStatus, StatusPart } from './playerStatus.ts';
import { shortTitle } from './shortTitle.ts';

/** `waiting`: for a note or a voice sample; it goes on by itself. `stopped`: by a failure. */
export type SmallPlayerState = 'playing' | 'preparing' | 'paused' | 'waiting' | 'finished' | 'stopped';
export type SmallPlayerButton = 'previous' | 'play' | 'pause' | 'next' | 'startAgain' | 'library';

export interface HeardBookFacts {
  /** The whole name. */
  title: string;
  /** The printed number; null where nothing can be read. */
  pageLabel: string | null;
  status: PlaybackStatus;
  isWaiting: boolean;
  hasFailed: boolean;
}

export interface SmallPlayerScreen { isLibrary: boolean; }

export interface SmallPlayer {
  state: SmallPlayerState;
  /** Joined with " · ". Only the name shrinks. */
  words: StatusPart[];
  /** What a press on the words does, with the whole name: for screen readers and the tooltip. */
  leadsTo: string;
  /** To be announced when it changes, and nothing else: no pages. */
  stateText: string;
  buttons: SmallPlayerButton[];
}

/** It is there while a book plays, and while one stands that was played since the app started. The book's own page has the pill instead. */
export const hasSmallPlayer = (heard: { wasPlayed: boolean; isOnItsPage: boolean } | null): boolean => heard !== null && heard.wasPlayed && !heard.isOnItsPage;

const stateOf = ({ status, isWaiting, hasFailed }: HeardBookFacts): SmallPlayerState => {
  if (hasFailed) return 'stopped';
  if (status === 'ended') return 'finished';
  return status === 'paused' && isWaiting ? 'waiting' : status;
};

const fixed = (text: string): StatusPart => ({ text, shrinks: false });

const STATE_TEXT: Record<SmallPlayerState, string> = { playing: 'Playing', preparing: PREPARING_AUDIO, paused: 'Paused', waiting: 'Paused', finished: 'Finished', stopped: VOICE_STOPPED };

const BUTTONS: Record<SmallPlayerState, readonly SmallPlayerButton[]> = {
  playing: ['previous', 'pause', 'next'],
  preparing: ['previous', 'pause', 'next'],
  paused: ['previous', 'play', 'next'],
  waiting: ['previous', 'play', 'next'],
  finished: ['startAgain', 'library'],
  // The book's banner says why, and has "Try again".
  stopped: [],
};

/** What the small player shows of the heard book. */
export const smallPlayer = (heard: HeardBookFacts, { isLibrary }: SmallPlayerScreen): SmallPlayer => {
  const { title, pageLabel } = heard;
  const state = stateOf(heard);
  const name: StatusPart = { text: shortTitle(title), shrinks: true };
  const words: Record<SmallPlayerState, StatusPart[]> = {
    playing: pageLabel === null ? [name] : [name, fixed(`p. ${pageLabel}`)],
    preparing: [fixed(STATE_TEXT.preparing)],
    paused: [fixed(STATE_TEXT.paused), name],
    waiting: [fixed(STATE_TEXT.waiting), name],
    finished: [fixed(STATE_TEXT.finished), name],
    stopped: [fixed(STATE_TEXT.stopped)],
  };
  return {
    state,
    words: words[state],
    leadsTo: `Back to ${title}${pageLabel === null ? '' : `, page ${pageLabel}`}`,
    stateText: STATE_TEXT[state],
    buttons: BUTTONS[state].filter((button) => button !== 'library' || !isLibrary),
  };
};
