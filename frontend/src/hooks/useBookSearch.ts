import { useCallback, useDeferredValue, useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import type { AppError } from '../api/errors';
import type { FoundPlace, SearchResults } from '../types/api';
import type { Block, DocumentId } from '../types/document';
import { foldQuery } from '../utils/fold';

export const MIN_QUERY_LENGTH = 2;
/** The core cuts what is longer. */
export const MAX_QUERY_LENGTH = 200;
const TYPING_PAUSE_MS = 150;

/** An answer, and the part of its places that the list shows. */
export interface FoundPlaces extends SearchResults {
  /** Another one for every answer. */
  answer: number;
  /** How many places stand before `items`. */
  first: number;
}

export interface BookSearch {
  /** What stands in the field. */
  query: string;
  setQuery: (query: string) => void;
  /** The field is empty and nothing is found, until the words are brought back or others are typed. */
  putAway: () => void;
  bringBack: () => void;
  /** The query as it is compared; empty while it is too short to search for. While letters come fast it lags behind the field, which never waits for the lists. */
  foldedQuery: string;
  /** The query of the last answer, for the marks in the text: none while the first search runs, and none once the field is cleared. */
  answeredQuery: string;
  /** The places found for the last query that was answered: they stay until the next answer, so the list doesn't blink. */
  results: FoundPlaces | null;
  /** `results` are those of the words in the field. */
  isAnswered: boolean;
  isSearching: boolean;
  error: AppError | null;
  retry: () => void;
  isLoadingMore: boolean;
  loadMore: () => void;
  loadEarlier: () => void;
  /** One of the places of `results`, counted from 0. Rejects when the words change meanwhile or the server can't answer. */
  placeAt: (index: number) => Promise<FoundPlace | undefined>;
  /** The list has this place, too. Call it after `placeAt`. */
  reveal: (index: number) => void;
}

/** The pages of one answer that were asked for so far. The server gives as many places at a time as in its first answer. */
interface AnswerPages {
  documentId: DocumentId;
  words: string;
  size: number;
  asked: Map<number, Promise<readonly FoundPlace[]>>;
  arrived: Map<number, readonly FoundPlace[]>;
  /** Other words are looked for. */
  signal: AbortSignal;
}

const askForPage = (pages: AnswerPages, page: number): Promise<readonly FoundPlace[]> => {
  const known = pages.asked.get(page);
  if (known !== undefined) return known;
  const asked = api.searchDocument(pages.documentId, { query: pages.words, offset: page * pages.size }, pages.signal).then(({ items }) => {
    pages.arrived.set(page, items);
    return items;
  });
  pages.asked.set(page, asked);
  asked.catch(() => pages.asked.delete(page));
  return asked;
};

/** The list with one more page: it grows at its ends, and begins anew somewhere else. */
const withPage = (shown: FoundPlaces, { size, arrived }: AnswerPages, page: number): FoundPlaces => {
  const items = arrived.get(page);
  const first = page * size;
  const end = shown.first + shown.items.length;
  if (items === undefined || (first >= shown.first && first < end)) return shown;
  if (first === end) return { ...shown, items: [...shown.items, ...items] };
  if (first + size === shown.first) return { ...shown, first, items: [...items, ...shown.items] };
  return { ...shown, first, items: [...items] };
};

/**
 * Finds words in the book's text and in the notes. A newer query cancels the older one, on the server too. Another `notesVersion` looks
 * through the notes again; the places in the text stay, because only another text (`blocks`) has others.
 */
export const useBookSearch = (documentId: DocumentId, blocks: readonly Block[], notesVersion = 0): BookSearch => {
  const [typed, setTyped] = useState('');
  const [isAway, setIsAway] = useState(false);
  const [results, setResults] = useState<FoundPlaces | null>(null);
  const [answered, setAnswered] = useState({ words: '', folded: '' });
  const [isSearching, setIsSearching] = useState(false);
  const [isLoadingMore, setIsLoadingMore] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [attempt, setAttempt] = useState(0);
  const pagesRef = useRef<AnswerPages | null>(null);
  const answerRef = useRef(0);
  const query = isAway ? '' : typed;
  const folded = foldQuery(typed);
  const isLongEnough = folded.length >= MIN_QUERY_LENGTH;
  const words = isLongEnough ? typed.trim() : '';
  const deferredQuery = useDeferredValue(isAway ? '' : folded);
  // A cleared field shows the chapters at once: the focus may be on its way to one of them.
  const foldedQuery = !isAway && isLongEnough && deferredQuery.length >= MIN_QUERY_LENGTH ? deferredQuery : '';

  const fail = useCallback((cause: unknown) => {
    if (isAbortError(cause)) return;
    console.error('Search failed', toAppError(cause).name);
    setError(toAppError(cause));
  }, []);

  useEffect(() => {
    if (words === '') return;
    const controller = new AbortController();
    const { signal } = controller;
    const timer = setTimeout(() => {
      setIsSearching(true);
      api.searchDocument(documentId, { query: words, offset: 0 }, signal).then((found) => {
        const { items } = found;
        pagesRef.current = { documentId, words, size: Math.max(1, items.length), asked: new Map([[0, Promise.resolve(items)]]), arrived: new Map([[0, items]]), signal };
        answerRef.current += 1;
        setResults({ ...found, first: 0, answer: answerRef.current });
        setAnswered({ words, folded: foldQuery(words) });
        setError(null);
        setIsSearching(false);
      }).catch((cause: unknown) => {
        if (isAbortError(cause)) return;
        fail(cause);
        setResults(null);
        setAnswered({ words: '', folded: '' });
        setIsSearching(false);
      });
    }, TYPING_PAUSE_MS);
    return () => {
      clearTimeout(timer);
      controller.abort();
      pagesRef.current = null;
      setAnswered((last) => (last.words === '' ? last : { ...last, words: '' }));
    };
  }, [documentId, blocks, words, attempt, fail]);

  const seenNotesRef = useRef(notesVersion);
  useEffect(() => {
    if (seenNotesRef.current === notesVersion) return;
    seenNotesRef.current = notesVersion;
    if (pagesRef.current === null) {
      // A search that is on its way may have read the old ones.
      setAttempt((count) => count + 1);
      return;
    }
    const { signal } = pagesRef.current;
    api.searchDocument(documentId, { query: pagesRef.current.words, offset: 0 }, signal).then(({ notes }) => setResults((shown) => (shown === null || signal.aborted ? shown : { ...shown, notes }))).catch(fail);
  }, [documentId, notesVersion, fail]);

  const change = useCallback((next: string) => {
    setTyped(next);
    setIsAway(false);
    if (foldQuery(next).length >= MIN_QUERY_LENGTH) return;
    setResults(null);
    setAnswered({ words: '', folded: '' });
    setError(null);
    setIsSearching(false);
  }, []);
  const putAway = useCallback(() => setIsAway(true), []);
  const bringBack = useCallback(() => setIsAway(false), []);

  const placeAt = useCallback(async (index: number): Promise<FoundPlace | undefined> => {
    const pages = pagesRef.current;
    if (pages === null) throw new DOMException('Other words are looked for', 'AbortError');
    const items = await askForPage(pages, Math.floor(index / pages.size)).catch((cause: unknown) => {
      fail(cause);
      throw cause;
    });
    pages.signal.throwIfAborted();
    return items[index % pages.size];
  }, [fail]);
  const reveal = useCallback((index: number) => setResults((shown) => {
    const pages = pagesRef.current;
    return shown === null || pages === null ? shown : withPage(shown, pages, Math.floor(index / pages.size));
  }), []);

  const load = (index: number) => {
    if (isLoadingMore) return;
    setIsLoadingMore(true);
    placeAt(index).then(() => reveal(index), () => {}).finally(() => setIsLoadingMore(false));
  };
  const loadMore = () => {
    if (results !== null) load(results.first + results.items.length);
  };
  const loadEarlier = () => {
    if (results !== null && results.first > 0) load(results.first - 1);
  };

  const retry = useCallback(() => setAttempt((count) => count + 1), []);
  return { query, setQuery: change, putAway, bringBack, foldedQuery, answeredQuery: isAway ? '' : answered.folded, results, isAnswered: words !== '' && answered.words === words, isSearching, error, retry, isLoadingMore, loadMore, loadEarlier, placeAt, reveal };
};
