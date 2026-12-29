import { useCallback, useEffect, useRef, useState } from 'react';
import { isAbortError, toAppError } from '../api/errors';
import type { AppError } from '../api/errors';
import { MAX_PAGE_SIZE, RECENT_PAGE_SIZE } from '../config/constants';
import type { ListResponse, PageRequest } from '../types/api';
import type { DocumentSummary } from '../types/document';

export interface BookPages {
  /** Whose answer this is; null before the first. */
  answeredBy: AskForBooks | null;
  books: DocumentSummary[];
  total: number;
  status: 'loading' | 'ready' | 'failed';
  error: AppError | null;
  /** When the list was fetched; "opened 2 hours ago" is measured from here. */
  loadedAt: Date;
  isLoadingMore: boolean;
  /** "Show more" failed; the loaded list stays. Cleared by the next try. */
  moreError: AppError | null;
  reload: () => void;
  loadMore: () => void;
  /** Shows this summary for its book, at its place in the list. */
  replaceBook: (book: DocumentSummary) => void;
}

/** Answers with a part of the list. Another function is another list. */
export type AskForBooks = (page: PageRequest, signal: AbortSignal) => Promise<ListResponse<DocumentSummary>>;

const notAmong = (books: readonly DocumentSummary[]): ((book: DocumentSummary) => boolean) => {
  const ids = new Set(books.map(({ id }) => id));
  return ({ id }) => !ids.has(id);
};

/** A list of books, page by page. Another `version` reads it again, as long as it was: a book came in, was removed or brought back. The list of before stays until the next one is there. */
export const useBookPages = (ask: AskForBooks, version: number): BookPages => {
  const [books, setBooks] = useState<DocumentSummary[]>([]);
  const [total, setTotal] = useState(0);
  const [answeredBy, setAnsweredBy] = useState<AskForBooks | null>(null);
  const [status, setStatus] = useState<BookPages['status']>('loading');
  const [error, setError] = useState<AppError | null>(null);
  const [loadedAt, setLoadedAt] = useState(() => new Date());
  const [isLoadingMore, setIsLoadingMore] = useState(false);
  const [moreError, setMoreError] = useState<AppError | null>(null);
  const [reloadToken, setReloadToken] = useState(0);

  /** Of the list that is shown: "Show more" of another one has nothing to add to it. */
  const actionsRef = useRef<AbortController | null>(null);
  const shownRef = useRef({ ask, count: 0 });
  useEffect(() => {
    if (shownRef.current.ask === ask) shownRef.current.count = books.length;
  }, [ask, books.length]);

  useEffect(() => {
    if (shownRef.current.ask !== ask) shownRef.current = { ask, count: 0 };
    const controller = new AbortController();
    actionsRef.current = controller;
    const limit = Math.min(MAX_PAGE_SIZE, Math.max(RECENT_PAGE_SIZE, shownRef.current.count));
    ask({ limit, offset: 0 }, controller.signal).then((page) => {
      setAnsweredBy(() => ask);
      setBooks(page.items);
      setTotal(page.total);
      setLoadedAt(new Date());
      setError(null);
      setMoreError(null);
      setStatus('ready');
    }).catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      const appError = toAppError(cause);
      console.error('The list of books failed', appError);
      setAnsweredBy(() => ask);
      setError(appError);
      setStatus('failed');
    });
    return () => {
      controller.abort();
      setIsLoadingMore(false);
    };
  }, [ask, version, reloadToken]);

  const reload = useCallback(() => {
    setStatus('loading');
    setReloadToken((token) => token + 1);
  }, []);

  const loadMore = useCallback(() => {
    const signal = actionsRef.current?.signal;
    if (isLoadingMore || signal === undefined) return;
    setIsLoadingMore(true);
    setMoreError(null);
    ask({ limit: RECENT_PAGE_SIZE, offset: books.length }, signal).then(async (page) => {
      // A book that was opened since then stands first on the server, and moved the others down: the page begins with some that are shown already, and that book is missing.
      const hasMoved = !page.items.every(notAmong(books));
      const first = hasMoved ? (await ask({ limit: RECENT_PAGE_SIZE, offset: 0 }, signal)).items : [];
      // Compared with what is shown by now: the list may have been read again since the press.
      setBooks((current) => {
        const above = first.filter(notAmong(current));
        return [...above, ...current, ...page.items.filter(notAmong([...above, ...current]))];
      });
      setTotal(page.total);
      setIsLoadingMore(false);
    }).catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      const appError = toAppError(cause);
      console.error('More books failed', appError);
      setMoreError(appError);
      setIsLoadingMore(false);
    });
  }, [ask, isLoadingMore, books]);

  const replaceBook = useCallback((book: DocumentSummary) => setBooks((current) => current.map((shown) => (shown.id === book.id ? book : shown))), []);

  return { answeredBy, books, total, status, error, loadedAt, isLoadingMore, moreError, reload, loadMore, replaceBook };
};
