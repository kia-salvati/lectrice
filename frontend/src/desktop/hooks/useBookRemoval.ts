import { useCallback, useEffect, useState } from 'react';
import type { DocumentId, DocumentSummary } from '../../types/document';
import { documentTitle } from '../../utils/documentTitle';
import type { BookRemovalFacts, DesktopCommands } from '../commands/types';
import { UNDO_REMOVE_MS } from '../config';
import type { ReportCommandError } from './useCommandErrors';

export interface RemovableBook { documentId: DocumentId; title: string; }

export interface BookRemoval {
  /** The book the question is about. `facts` is null until the shell has measured it. */
  asking: (RemovableBook & { facts: BookRemovalFacts | null }) | null;
  /** The books that can still be brought back, in the order they were removed. Another removal gives all of them the full time again. */
  removed: readonly RemovableBook[];
  /** Grows with every removal and undo: the library reads its list again. */
  listVersion: number;
  ask: (book: DocumentSummary) => void;
  keep: () => void;
  remove: (deleteExports: boolean) => void;
  /** Brings all of them back. */
  undo: () => void;
  /** Ends the undo time now. */
  settle: () => void;
  /** Adding its PDF again brought this book back. */
  cameBack: (documentId: DocumentId) => void;
}

/** The same list when the book isn't in it, so that its time goes on. */
const without = (books: readonly RemovableBook[], documentId: DocumentId): readonly RemovableBook[] => {
  const others = books.filter((book) => book.documentId !== documentId);
  return others.length === books.length ? books : others;
};

/** "Remove from library": the question, the removal, and the seconds in which it can be undone. `stopHearing` ends the voice of the book, if it is the heard one, and saves its place. */
export const useBookRemoval = (commands: DesktopCommands, report: ReportCommandError, stopHearing: (documentId: DocumentId) => Promise<void>): BookRemoval => {
  const [asking, setAsking] = useState<BookRemoval['asking']>(null);
  const [removed, setRemoved] = useState<readonly RemovableBook[]>([]);
  /** How many removals the shell hasn't answered yet. */
  const [underWay, setUnderWay] = useState(0);
  const [listVersion, setListVersion] = useState(0);

  const ask = useCallback((book: DocumentSummary) => {
    setAsking({ documentId: book.id, title: documentTitle(book), facts: null });
    commands.bookRemovalFacts(book.id).then((facts) => {
      setAsking((current) => (current?.documentId === book.id ? { ...current, facts } : current));
    }).catch((cause: unknown) => {
      setAsking(null);
      report('book_removal_facts', "Couldn't remove the book")(cause);
    });
  }, [commands, report]);

  const keep = useCallback(() => setAsking(null), []);

  const remove = useCallback((deleteExports: boolean) => {
    if (asking === null) return;
    const { documentId, title } = asking;
    setAsking(null);
    setUnderWay((count) => count + 1);
    stopHearing(documentId).then(() => commands.bookRemove(documentId, deleteExports)).then(() => {
      setRemoved((books) => [...without(books, documentId), { documentId, title }]);
      setListVersion((version) => version + 1);
    }).catch(report('book_remove', "Couldn't remove the book")).finally(() => setUnderWay((count) => count - 1));
  }, [asking, commands, report, stopHearing]);

  const undo = useCallback(() => {
    if (removed.length === 0) return;
    setRemoved([]);
    const restored = removed.map(({ documentId }) => commands.bookRestore(documentId).catch(report('book_restore', "Couldn't bring the book back")));
    void Promise.all(restored).then(() => setListVersion((version) => version + 1));
  }, [removed, commands, report]);

  // The books are gone from the list already, so a failed delete is only logged; the shell tries again at the next start.
  const settle = useCallback(() => {
    setRemoved([]);
    commands.bookPurge().catch((cause: unknown) => console.error('Deleting the removed books failed', cause));
  }, [commands]);

  const cameBack = useCallback((documentId: DocumentId) => setRemoved((books) => without(books, documentId)), []);

  // Not while another removal is under way: the shell deletes everything that is removed, so also that book.
  useEffect(() => {
    if (removed.length === 0 || underWay > 0) return;
    const timer = setTimeout(settle, UNDO_REMOVE_MS);
    return () => clearTimeout(timer);
  }, [removed, underWay, settle]);

  return { asking, removed, listVersion, ask, keep, remove, undo, settle, cameBack };
};
