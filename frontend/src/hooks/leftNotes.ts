import { useSyncExternalStore } from 'react';
import { api } from '../api';
import { hasErrorName, toAppError } from '../api/errors';
import type { DocumentId } from '../types/document';
import { NOTE_NOT_SAVED, notSavedText } from '../utils/notSavedText';

/** A note as it was typed, and the sentence it belongs to. No note is ''. */
interface TypedNote {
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
  /** What is typed and not saved yet. */
  unsaved: () => TypedNote | null;
  /** Saves it and closes the card. False: it stays open, because the note could not be saved. */
  finish: () => Promise<boolean>;
}

/** Of this window only and gone with it, unlike a stored setting: notes are nobody else's business. */
const RELOAD_KEY = 'lectrice.unsavedNotes';

let left: readonly LeftNote[] = [];
/** Those that the person was told of when the window was to close. */
let toldBeforeClosing = '';
let openDraft: OpenDraft | null = null;
let underWay: Promise<unknown> = Promise.resolve();
const listeners = new Set<() => void>();

const change = (next: readonly LeftNote[]): void => {
  left = next;
  listeners.forEach((listener) => listener());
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

/** A book's bookmarks are read only after its last changes have arrived. */
export const trackChange = (saving: Promise<unknown>): void => {
  underWay = Promise.allSettled([underWay, saving]);
};
export const changesArrived = (): Promise<unknown> => underWay;

const trySaving = async (typed: TypedNote): Promise<void> => {
  try {
    await api.setBookmark(typed.documentId, typed.sentenceId, typed.note);
  } catch (cause) {
    console.error('Saving a note failed', toAppError(cause).name);
    // Its book was removed meanwhile.
    if (!hasErrorName(cause, 'DocumentNotFound')) keepLeftNote({ ...typed, problem: notSavedText(NOTE_NOT_SAVED, toAppError(cause)) });
  }
};

export const retryLeftNote = (note: LeftNote): void => {
  takeLeftNote(note);
  trackChange(trySaving(note));
};

/** Tries all of them once more, one after the other. False: some are still refused, and the person wasn't told before. */
const saveLeftNotes = async (): Promise<boolean> => {
  for (const note of left) {
    takeLeftNote(note);
    await trySaving(note);
  }
  if (left.length === 0) return true;
  const refused = JSON.stringify(left);
  const isTold = refused === toldBeforeClosing;
  toldBeforeClosing = refused;
  return isTold;
};

/** Null: no note is being written. */
export const setOpenDraft = (draft: OpenDraft | null): void => {
  openDraft = draft;
  listeners.forEach((listener) => listener());
};

/** Whether a note would be lost if the app ended now: one is being written, or waits to be saved. */
export const useHasUnsavedNotes = (): boolean => useSyncExternalStore(subscribe, () => openDraft !== null || left.length > 0);

/** Before the window closes. False: it should stay open, a note could not be saved and says so. */
export const finishWriting = async (): Promise<boolean> => {
  const isFinished = await (openDraft?.finish() ?? true);
  await changesArrived();
  const areLeftSaved = await saveLeftNotes();
  return isFinished && areLeftSaved;
};

const readAfterReload = (): TypedNote[] => {
  try {
    const stored = sessionStorage.getItem(RELOAD_KEY);
    sessionStorage.removeItem(RELOAD_KEY);
    return stored === null ? [] : (JSON.parse(stored) as TypedNote[]);
  } catch {
    return [];
  }
};

/** The page may be back after days, and its last request may have saved the note already: it never writes over what came after it. */
const saveAfterReload = async (typed: TypedNote): Promise<void> => {
  const kept = await api.listBookmarks(typed.documentId).catch(() => null);
  const now = kept === null ? typed.before : kept.find((bookmark) => bookmark.sentenceId === typed.sentenceId)?.note ?? '';
  if (now === typed.note) return;
  if (now === typed.before) await trySaving(typed);
  else keepLeftNote({ ...typed, problem: `${NOTE_NOT_SAVED} It was changed somewhere else meanwhile.` });
};

/** Notes outlive a reload of the page: what isn't saved when it goes is saved when it is back. */
export const startLeftNotes = (): void => {
  readAfterReload().forEach((typed) => trackChange(saveAfterReload(typed)));
  // It was only put aside, with everything in it.
  window.addEventListener('pageshow', (event) => {
    if (event.persisted) sessionStorage.removeItem(RELOAD_KEY);
  });
  window.addEventListener('pagehide', () => {
    const draft = openDraft?.unsaved() ?? null;
    const unsaved: TypedNote[] = draft === null ? [...left] : [...left, draft];
    if (unsaved.length === 0) return;
    try {
      sessionStorage.setItem(RELOAD_KEY, JSON.stringify(unsaved));
    } catch {
      // The request below is the other way.
    }
    // The page may not come back: a browser still sends this one.
    if (draft) api.setBookmark(draft.documentId, draft.sentenceId, draft.note, { outlivesPage: true }).catch(() => {});
  });
};
