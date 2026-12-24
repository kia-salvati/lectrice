import { useCallback, useState } from 'react';
import { api } from '../api';
import { hasErrorName, toAppError } from '../api/errors';
import { useAnnounce } from '../components/Announcer/useAnnounce';
import type { DocumentSummary } from '../types/document';
import { nameToSave } from '../utils/bookName';
import { documentTitle } from '../utils/documentTitle';
import { notSavedText } from '../utils/notSavedText';

export interface BookRename {
  /** The book whose name is asked for. */
  book: DocumentSummary | null;
  isSaving: boolean;
  /** Why the last try didn't work; the question stays open. */
  problem: string | null;
  ask: (book: DocumentSummary) => void;
  close: () => void;
  save: (typed: string) => void;
  /** Back to the PDF's own name. */
  reset: () => void;
}

/** Gives a book another name. `onRenamed` gets it as the server keeps it. */
export const useBookRename = (onRenamed: (book: DocumentSummary) => void): BookRename => {
  const announce = useAnnounce();
  const [book, setBook] = useState<DocumentSummary | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  const ask = useCallback((next: DocumentSummary) => {
    setBook(next);
    setProblem(null);
  }, []);
  const close = useCallback(() => setBook(null), []);

  const send = (title: string | null) => {
    if (book === null || isSaving) return;
    setIsSaving(true);
    setProblem(null);
    api.renameDocument(book.id, title).then((renamed) => {
      setBook(null);
      onRenamed(renamed);
      announce(`Renamed to “${documentTitle(renamed)}”`);
    }).catch((cause: unknown) => {
      console.error('Renaming failed', cause);
      setProblem(hasErrorName(cause, 'RequestInvalid') ? 'This name has no letters that can be seen.' : notSavedText('The name was not saved.', toAppError(cause)));
    }).finally(() => setIsSaving(false));
  };

  const save = (typed: string) => {
    if (book === null) return;
    const title = nameToSave(book, typed);
    if (title === undefined) close();
    else send(title);
  };

  return { book, isSaving, problem, ask, close, save, reset: () => send(null) };
};
