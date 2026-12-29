import { useCallback, useEffect, useState } from 'react';
import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import type { DamagedBook, DocumentSummary } from '../types/document';
import { useBookFinder } from './useBookFinder';
import type { BookFinder } from './useBookFinder';
import { useBookPages } from './useBookPages';
import type { BookPages } from './useBookPages';

export interface Library {
  /** Every book, the last opened first. */
  all: BookPages;
  finder: BookFinder;
  /** Books that are missing in the list because their saved data can't be read. */
  damaged: DamagedBook[];
  /** After a list that could not be loaded. */
  reload: () => void;
  replaceBook: (book: DocumentSummary) => void;
}

/** The books of the library. Another `listVersion` reads the lists again. */
export const useLibrary = (listVersion: number): Library => {
  const all = useBookPages(api.listDocuments, listVersion);
  const finder = useBookFinder(listVersion);
  const [damaged, setDamaged] = useState<DamagedBook[]>([]);
  const [attempt, setAttempt] = useState(0);
  const { replaceBook: replaceInAll, reload: reloadAll } = all;
  const { replaceBook: replaceInFound } = finder;

  useEffect(() => {
    const controller = new AbortController();
    // Only a hint: the list is shown without it.
    api.listDamagedBooks(controller.signal).then(setDamaged).catch((cause: unknown) => {
      if (!isAbortError(cause)) console.warn('Asking for damaged books failed', toAppError(cause));
    });
    return () => controller.abort();
  }, [listVersion, attempt]);

  const reload = useCallback(() => {
    reloadAll();
    setAttempt((count) => count + 1);
  }, [reloadAll]);

  const replaceBook = useCallback((book: DocumentSummary) => {
    replaceInAll(book);
    replaceInFound(book);
  }, [replaceInAll, replaceInFound]);

  return { all, finder, damaged, reload, replaceBook };
};
