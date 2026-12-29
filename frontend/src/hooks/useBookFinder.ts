import { useEffect, useMemo, useState } from 'react';
import { api } from '../api';
import type { ListResponse } from '../types/api';
import type { DocumentSummary } from '../types/document';
import { foldQuery } from '../utils/fold';
import { useBookPages } from './useBookPages';
import type { AskForBooks, BookPages } from './useBookPages';

const TYPING_PAUSE_MS = 150;

export interface BookFinder {
  /** What stands in the field. */
  query: string;
  setQuery: (query: string) => void;
  /** The books with these words, as last answered; null: nothing is looked for, or the first answer isn't there yet. */
  found: BookPages | null;
  replaceBook: BookPages['replaceBook'];
}

const NO_BOOKS: Promise<ListResponse<DocumentSummary>> = Promise.resolve({ items: [], total: 0, limit: 0, offset: 0 });
const askForNothing: AskForBooks = () => NO_BOOKS;

/** Finds books by their name or file name. A newer query cancels the older one, on the server too. */
export const useBookFinder = (listVersion: number): BookFinder => {
  const [query, setQuery] = useState('');
  /** Looked for, after a short rest from typing. */
  const [words, setWords] = useState('');
  const typed = foldQuery(query) === '' ? '' : query.trim();
  // A cleared field shows the whole list at once.
  if (typed === '' && words !== '') setWords('');

  useEffect(() => {
    if (typed === '') return;
    const timer = setTimeout(() => setWords(typed), TYPING_PAUSE_MS);
    return () => clearTimeout(timer);
  }, [typed]);

  const ask = useMemo<AskForBooks>(() => (words === '' ? askForNothing : (page, signal) => api.findDocuments(words, page, signal)), [words]);
  const pages = useBookPages(ask, listVersion);
  const isAnswered = pages.answeredBy !== null && pages.answeredBy !== askForNothing;
  return { query, setQuery, found: words !== '' && isAnswered ? pages : null, replaceBook: pages.replaceBook };
};
