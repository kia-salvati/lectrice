import { useSyncExternalStore } from 'react';
import { api } from '../api';
import { hasErrorName, toAppError } from '../api/errors';
import type { DocumentId } from '../types/document';
import { NOTE_NOT_SAVED, notSavedText } from '../utils/notSavedText';

/** A note as it was typed, and the sentence it belongs to. No note is ''. */
export interface TypedNote {
  documentId: DocumentId;
  sentenceId: number;
  note: string;
  /** The one that the server had then. */
  before: string;
}

/** A note whose card is gone and that could not be saved. It stays here until it is, as long as the page lives. */
export interface LeftNote extends TypedNote { problem: string; }

/** The card a note is being written in. */
export interface OpenDraft {
  /** The card has its field open. False: it only shows the note. */
  isWriting: boolean;
  /** What is typed and not saved yet. */
  unsaved: () => TypedNote | null;
  /** Saves it and closes the card. False: it stays open, because the note could not be saved. */
  finish: () => Promise<boolean>;
}

/** Of this window only and gone with it, unlike a stored setting: notes are nobody else's business. */
const UNSAVED_KEY = 'lectrice.unsavedNotes';

let left: readonly LeftNote[] = [];
/** Notes without a card that the server hasn't answered yet: if the page ends now, their requests may never have arrived. Asked each time, because the server can answer for an older save of the same card meanwhile. */
let onTheirWay: readonly (() => TypedNote)[] = [];
/** Those that the person was told of when the window was to close. */
let toldBeforeClosing = '';
let openDraft: OpenDraft | null = null;
let underWay: Promise<unknown> = Promise.resolve();
const listeners = new Set<() => void>();

const unsavedNotes = (): TypedNote[] => {
  const draft = openDraft?.unsaved() ?? null;
  return [...left, ...onTheirWay.map((typedNow) => typedNow()), ...(draft === null ? [] : [draft])];
};

/** At every letter and every answer: a page whose process dies says no goodbye, and what isn't saved is gone with it. */
export const keepUnsaved = (): void => {
  const unsaved = unsavedNotes();
  try {
    if (unsaved.length === 0) sessionStorage.removeItem(UNSAVED_KEY);
    else sessionStorage.setItem(UNSAVED_KEY, JSON.stringify(unsaved));
  } catch (cause) {
    console.warn('What is not saved yet is not kept for a reload', toAppError(cause).name);
  }
};

const tell = (): void => {
  keepUnsaved();
  listeners.forEach((listener) => listener());
};

const change = (next: readonly LeftNote[]): void => {
  left = next;
  tell();
};

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

export const useLeftNotes = (): readonly LeftNote[] => useSyncExternalStore(subscribe, () => left);

export const keepLeftNote = (note: LeftNote): void => change([...left.filter((other) => other.documentId !== note.documentId || other.sentenceId !== note.sentenceId), note]);

/** Somebody takes care of it now. */
export const takeLeftNote = (note: LeftNote): void => change(left.filter((other) => other !== note));

/** For a note without a card: it is kept for a reload until `saving` has answered with null, or with why it was refused. Then it stays here for later. */
export const keepUntilSaved = async (typedNow: () => TypedNote, saving: Promise<string | null>): Promise<string | null> => {
  onTheirWay = [...onTheirWay, typedNow];
  tell();
  const problem = await saving;
  onTheirWay = onTheirWay.filter((other) => other !== typedNow);
  if (problem === null) tell();
  else keepLeftNote({ ...typedNow(), problem });
  return problem;
};

/** A book's bookmarks are read only after its last changes have arrived. */
export const trackChange = (saving: Promise<unknown>): void => {
  underWay = Promise.allSettled([underWay, saving]);
};
export const changesArrived = (): Promise<unknown> => underWay;

const save = async ({ documentId, sentenceId, note }: TypedNote): Promise<string | null> => {
  try {
    await api.setBookmark(documentId, sentenceId, note);
    return null;
  } catch (cause) {
    console.error('Saving a note failed', toAppError(cause).name);
    // Its book was removed meanwhile.
    return hasErrorName(cause, 'DocumentNotFound') ? null : notSavedText(NOTE_NOT_SAVED, toAppError(cause));
  }
};

/** At every moment it is kept: here, or on its way. */
const trySavingLeft = (note: LeftNote): Promise<unknown> => {
  const saving = keepUntilSaved(() => note, save(note));
  takeLeftNote(note);
  return saving;
};

export const retryLeftNote = (note: LeftNote): void => trackChange(trySavingLeft(note));

/** Tries all of them once more, one after the other. False: some are still refused, and the person wasn't told before. */
const saveLeftNotes = async (): Promise<boolean> => {
  for (const note of left) await trySavingLeft(note);
  if (left.length === 0) return true;
  const refused = JSON.stringify(left);
  const isTold = refused === toldBeforeClosing;
  toldBeforeClosing = refused;
  return isTold;
};

/** Null: no note is being written. */
export const setOpenDraft = (draft: OpenDraft | null): void => {
  openDraft = draft;
  tell();
};

/** Whether a note would be lost if the app ended now: one is being written, is on its way, or waits to be saved. */
export const useHasUnsavedNotes = (): boolean => useSyncExternalStore(subscribe, () => openDraft !== null || left.length > 0 || onTheirWay.length > 0);

const isWriting = (): boolean => openDraft?.isWriting ?? false;
/** Somebody writes a note now: nothing may take it away or come in between. */
export const useIsWritingNote = (): boolean => useSyncExternalStore(subscribe, isWriting);

/** Before the window closes. False: it should stay open, a note could not be saved and says so. */
export const finishWriting = async (): Promise<boolean> => {
  const isFinished = await (openDraft?.finish() ?? true);
  await changesArrived();
  const areLeftSaved = await saveLeftNotes();
  return isFinished && areLeftSaved;
};

const readAfterReload = (): TypedNote[] => {
  try {
    const stored = sessionStorage.getItem(UNSAVED_KEY);
    return stored === null ? [] : (JSON.parse(stored) as TypedNote[]);
  } catch {
    return [];
  }
};

/** The page may be back after days, and its last request may have saved the note already: it never writes over what came after it. */
const saveAfterReload = async (typed: TypedNote): Promise<string | null> => {
  const kept = await api.listBookmarks(typed.documentId).catch(() => null);
  const now = kept === null ? typed.before : kept.find((bookmark) => bookmark.sentenceId === typed.sentenceId)?.note ?? '';
  if (now === typed.note) return null;
  return now === typed.before ? save(typed) : `${NOTE_NOT_SAVED} It was changed somewhere else meanwhile.`;
};

/** Notes outlive a reload of the page: what isn't saved when it goes is saved when it is back. */
export const startLeftNotes = (): void => {
  let before: Promise<unknown> = Promise.resolve();
  // One after the other: two of them can belong to the same sentence, the newer one last.
  for (const typed of readAfterReload()) {
    const saving = before.then(() => saveAfterReload(typed));
    before = saving;
    trackChange(keepUntilSaved(() => typed, saving));
  }
  // It was only put aside, with everything in it.
  window.addEventListener('pageshow', (event) => {
    if (event.persisted) keepUnsaved();
  });
  window.addEventListener('pagehide', () => {
    const draft = openDraft?.unsaved() ?? null;
    // The page may not come back: a browser still sends this one.
    if (draft) api.setBookmark(draft.documentId, draft.sentenceId, draft.note, { outlivesPage: true }).catch(() => {});
  });
};
