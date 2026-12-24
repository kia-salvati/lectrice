import { useCallback, useDeferredValue, useEffect, useState } from 'react';
import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import type { AppError } from '../api/errors';
import type { FoundPlace, SearchResults } from '../types/api';
import type { DocumentId } from '../types/document';
import { foldQuery } from '../utils/fold';

export const MIN_QUERY_LENGTH = 2;
/** The core cuts what is longer. */
export const MAX_QUERY_LENGTH = 200;
const TYPING_PAUSE_MS = 150;

export interface BookSearch {
  /** What stands in the field. */
  query: string;
  setQuery: (query: string) => void;
  /** The query as it is compared; empty while it is too short to search for. While letters come fast it lags behind the field, which never waits for the lists. */
  foldedQuery: string;
  /** The query of the last answer, for the marks in the text: none while the first search runs, and none once the field is cleared. */
  answeredQuery: string;
  /** The places found for the last query that was answered: they stay until the next answer, so the list doesn't blink. */
  results: SearchResults | null;
  isSearching: boolean;
  error: AppError | null;
  retry: () => void;
  isLoadingMore: boolean;
  loadMore: () => void;
}

/** Finds words in the book's text and in the notes. A newer query cancels the older one, on the server too; another `notesVersion` looks again. */
export const useBookSearch = (documentId: DocumentId, notesVersion = 0): BookSearch => {
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<SearchResults | null>(null);
  const [answeredQuery, setAnsweredQuery] = useState('');
  const [isSearching, setIsSearching] = useState(false);
  const [isLoadingMore, setIsLoadingMore] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [attempt, setAttempt] = useState(0);
  const folded = foldQuery(query);
  const isLongEnough = folded.length >= MIN_QUERY_LENGTH;
  const words = isLongEnough ? query.trim() : '';
  const deferredQuery = useDeferredValue(folded);
  // A cleared field shows the chapters at once: the focus may be on its way to one of them.
  const foldedQuery = isLongEnough && deferredQuery.length >= MIN_QUERY_LENGTH ? deferredQuery : '';

  useEffect(() => {
    if (words === '') return;
    const controller = new AbortController();
    const timer = setTimeout(() => {
      setIsSearching(true);
      api.searchDocument(documentId, { query: words, offset: 0 }, controller.signal).then((found) => {
        setResults(found);
        setAnsweredQuery(foldQuery(words));
        setError(null);
        setIsSearching(false);
      }).catch((cause: unknown) => {
        if (isAbortError(cause)) return;
        console.error('Search failed', toAppError(cause).name);
        setError(toAppError(cause));
        setResults(null);
        setAnsweredQuery('');
        setIsSearching(false);
      });
    }, TYPING_PAUSE_MS);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [documentId, words, attempt, notesVersion]);

  const change = useCallback((next: string) => {
    setQuery(next);
    if (foldQuery(next).length >= MIN_QUERY_LENGTH) return;
    setResults(null);
    setAnsweredQuery('');
    setError(null);
    setIsSearching(false);
  }, []);

  const loadMore = () => {
    if (results === null || isLoadingMore) return;
    setIsLoadingMore(true);
    const before = results;
    api.searchDocument(documentId, { query: words, offset: before.items.length }).then((more) => {
      // A new search may have come in between.
      setResults((shown) => (shown === before ? { total: more.total, items: [...before.items, ...more.items] satisfies FoundPlace[], notes: before.notes } : shown));
    }).catch((cause: unknown) => setError(toAppError(cause))).finally(() => setIsLoadingMore(false));
  };

  const retry = useCallback(() => setAttempt((count) => count + 1), []);
  return { query, setQuery: change, foldedQuery, answeredQuery, results, isSearching, error, retry, isLoadingMore, loadMore };
};
