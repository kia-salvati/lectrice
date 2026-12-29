import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import { useAnnounce } from '../components/Announcer/useAnnounce';
import type { Bookmark } from '../types/api';
import type { Block, DocumentId } from '../types/document';
import { NOTE_NOT_SAVED, notSavedText } from '../utils/notSavedText';
import { changesArrived, keepUntilSaved, trackChange } from './leftNotes';

export const UNDO_DELETE_MS = 8000;

/** What marking a sentence came to. */
export interface Marked {
  bookmark: Bookmark;
  /** False: it was there already, and the page didn't know. */
  isNew: boolean;
}

export interface Bookmarks {
  /** In the order of the book. */
  items: readonly Bookmark[];
  /** The one deleted last in the list, while it can still be brought back. It stands at its place there. */
  deleted: Bookmark | null;
  /** Why the last change didn't work. */
  problem: string | null;
  dismissProblem: () => void;
  /** Goes up when the server has taken a change. */
  changes: number;
  /** Marks the sentence and never touches a note that is there. Answers null when it was refused, which it tells itself. */
  add: (sentenceId: number) => Promise<Marked | null>;
  /** '': no note. Answers null, or why it was not saved, which is the caller's to tell. */
  saveNote: (sentenceId: number, note: string) => Promise<string | null>;
  /** With its note. When that is refused, the note is kept for later. */
  bringBack: (bookmark: Bookmark) => Promise<void>;
  remove: (sentenceId: number) => Promise<void>;
  removeInList: (bookmark: Bookmark) => void;
  undoInList: () => void;
}

/** `answer`: the server's. */
type Sent<Answer> = { problem: null; answer: Answer } | { problem: string };

const inOrder = (items: readonly Bookmark[], added: Bookmark): Bookmark[] => [...items.filter((item) => item.sentenceId !== added.sentenceId), added].sort((a, b) => a.sentenceId - b.sentenceId);
const without = (items: readonly Bookmark[], sentenceId: number): Bookmark[] => items.filter((item) => item.sentenceId !== sentenceId);

/** The book's bookmarks. Another text (`blocks`) or `version` reads them again: they were moved with it, or changed elsewhere. A change shows at once and is taken back if the server refuses it. */
export const useBookmarks = (documentId: DocumentId, blocks: readonly Block[], version = 0): Bookmarks => {
  const announce = useAnnounce();
  const [items, setItems] = useState<readonly Bookmark[]>([]);
  const [deleted, setDeleted] = useState<Bookmark | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [changes, setChanges] = useState(0);
  /** Changes go one after the other, so a slow one can't arrive after a newer one. */
  const laneRef = useRef<Promise<unknown>>(Promise.resolve());
  /** Sentence → the number of its newest change. */
  const newestRef = useRef(new Map<number, number>());
  /** Whether `items` is what the server has. */
  const isKnownRef = useRef(false);

  const load = useCallback(async (signal?: AbortSignal): Promise<readonly Bookmark[]> => {
    const kept = await api.listBookmarks(documentId, signal);
    isKnownRef.current = true;
    setItems(kept);
    return kept;
  }, [documentId]);

  useEffect(() => {
    const controller = new AbortController();
    isKnownRef.current = false;
    const loading = changesArrived().then(() => load(controller.signal));
    laneRef.current = Promise.allSettled([laneRef.current, loading]);
    loading.catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      console.error('Bookmarks failed', cause);
      setProblem('Your bookmarks could not be loaded.');
    });
    return () => controller.abort();
  }, [load, blocks, version]);

  useEffect(() => {
    if (deleted === null) return;
    const timer = setTimeout(() => setDeleted(null), UNDO_DELETE_MS);
    return () => clearTimeout(timer);
  }, [deleted]);

  /** `failed` says what didn't happen. */
  const send = useCallback(<Answer>(failed: string, change: () => Promise<Answer>): Promise<Sent<Answer>> => {
    setProblem(null);
    const sent = laneRef.current.then(change).then((answer): Sent<Answer> => {
      setChanges((count) => count + 1);
      return { problem: null, answer };
    }, (cause: unknown): Sent<Answer> => {
      console.error('Bookmark change failed', cause);
      return { problem: notSavedText(failed, toAppError(cause)) };
    });
    // After a refusal, what the server has is what counts.
    laneRef.current = sent.then(({ problem: why }) => (why === null ? undefined : load())).catch((cause: unknown) => console.warn('Bookmarks could not be read again', cause));
    trackChange(laneRef.current);
    return sent;
  }, [load]);

  /** Counts the changes of a sentence: the answer to an older one says nothing about how it is now. */
  const startChange = useCallback((sentenceId: number) => {
    const number = (newestRef.current.get(sentenceId) ?? 0) + 1;
    newestRef.current.set(sentenceId, number);
    return () => newestRef.current.get(sentenceId) === number;
  }, []);

  /** Shows the change at once. `keep` answers with the bookmark as the server has it then. */
  const set = useCallback((failed: string, sentenceId: number, change: Partial<Bookmark>, keep: () => Promise<Bookmark>) => {
    const isNewest = startChange(sentenceId);
    setItems((shown) => inOrder(shown, { createdAt: new Date().toISOString(), ...shown.find((item) => item.sentenceId === sentenceId), ...change, sentenceId }));
    return send(failed, async () => {
      const kept = await keep();
      if (isNewest()) setItems((shown) => inOrder(shown, kept));
      return kept;
    });
  }, [send, startChange]);

  const saveNote = useCallback(async (sentenceId: number, note: string) => {
    const { problem: why } = await set(NOTE_NOT_SAVED, sentenceId, { note: note || undefined }, () => api.setBookmark(documentId, sentenceId, note));
    return why;
  }, [documentId, set]);

  const mark = useCallback(async (sentenceId: number): Promise<Marked | null> => {
    // Only the server knows what is there, as long as its list hasn't come.
    const isKnown = isKnownRef.current;
    let isThere = false;
    const sent = await set('The bookmark was not saved.', sentenceId, {}, async () => {
      const there = isKnown ? undefined : (await load()).find((item) => item.sentenceId === sentenceId);
      isThere = there !== undefined;
      return there ?? api.setBookmark(documentId, sentenceId, null);
    });
    if (sent.problem === null) return { bookmark: sent.answer, isNew: !isThere && sent.answer.note === undefined };
    setProblem(sent.problem);
    return null;
  }, [documentId, set, load]);

  const add = useCallback((sentenceId: number) => {
    announce('Bookmarked');
    return mark(sentenceId);
  }, [mark, announce]);

  const bringBack = useCallback(async ({ sentenceId, note }: Bookmark) => {
    announce('Bookmark is back');
    if (note === undefined) {
      await mark(sentenceId);
      return;
    }
    await keepUntilSaved(() => ({ documentId, sentenceId, before: '', note }), saveNote(sentenceId, note));
  }, [documentId, mark, saveNote, announce]);

  const remove = useCallback(async (sentenceId: number) => {
    const isNewest = startChange(sentenceId);
    setItems((shown) => without(shown, sentenceId));
    announce('Bookmark deleted');
    const { problem: why } = await send('The bookmark was not deleted.', async () => {
      await api.deleteBookmark(documentId, sentenceId);
      if (isNewest()) setItems((shown) => without(shown, sentenceId));
    });
    if (why !== null) setProblem(why);
  }, [documentId, send, startChange, announce]);

  const removeInList = useCallback((bookmark: Bookmark) => {
    void remove(bookmark.sentenceId);
    setDeleted(bookmark);
  }, [remove]);

  const undoInList = useCallback(() => {
    if (deleted === null) return;
    setDeleted(null);
    void bringBack(deleted);
  }, [deleted, bringBack]);

  const dismissProblem = useCallback(() => setProblem(null), []);
  return { items, deleted, problem, dismissProblem, changes, add, saveNote, bringBack, remove, removeInList, undoInList };
};
