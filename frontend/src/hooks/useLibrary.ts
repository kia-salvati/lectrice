import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import type { AppError } from '../api/errors';
import { MAX_PAGE_SIZE, RECENT_PAGE_SIZE } from '../config/constants';
import type { DamagedBook, DocumentSummary } from '../types/document';

export interface Library {
  recent: DocumentSummary[];
  total: number;
  recentStatus: 'loading' | 'ready' | 'failed';
  recentError: AppError | null;
  /** Books that are missing in the list because their saved data can't be read. */
  damaged: DamagedBook[];
  /** When the list was fetched; "opened 2 hours ago" is measured from here. */
  recentLoadedAt: Date;
  isLoadingMore: boolean;
  /** "Show more" failed; the loaded list stays. Cleared by the next try. */
  moreError: AppError | null;
  reloadRecent: () => void;
  loadMore: () => void;
  /** Shows this summary for its book, at its place in the list. */
  replaceBook: (book: DocumentSummary) => void;
}

/** Recent documents, paged. Another `listVersion` reads the list again, as long as it was: a book came in, was removed or brought back. */
export const useLibrary = (listVersion: number): Library => {
  const [recent, setRecent] = useState<DocumentSummary[]>([]);
  const [total, setTotal] = useState(0);
  const [recentStatus, setRecentStatus] = useState<Library['recentStatus']>('loading');
  const [recentError, setRecentError] = useState<AppError | null>(null);
  const [damaged, setDamaged] = useState<DamagedBook[]>([]);
  const [recentLoadedAt, setRecentLoadedAt] = useState(() => new Date());
  const [isLoadingMore, setIsLoadingMore] = useState(false);
  const [moreError, setMoreError] = useState<AppError | null>(null);
  const [reloadToken, setReloadToken] = useState(0);

  // "Show more" is aborted when the page goes away.
  const actionsRef = useRef<AbortController | null>(null);
  useEffect(() => {
    const controller = new AbortController();
    actionsRef.current = controller;
    return () => controller.abort();
  }, []);

  const failRecent = useCallback((cause: unknown) => {
    if (isAbortError(cause)) return;
    const error = toAppError(cause);
    console.error('Recent documents failed', error);
    setRecentError(error);
    setRecentStatus('failed');
  }, []);

  const loadedCount = useRef(0);
  useEffect(() => {
    loadedCount.current = recent.length;
  }, [recent.length]);

  useEffect(() => {
    const controller = new AbortController();
    const limit = Math.min(MAX_PAGE_SIZE, Math.max(RECENT_PAGE_SIZE, loadedCount.current));
    api.listDocuments({ limit, offset: 0 }, controller.signal).then((page) => {
      setRecent(page.items);
      setTotal(page.total);
      setRecentLoadedAt(new Date());
      setRecentError(null);
      setRecentStatus('ready');
    }).catch(failRecent);
    // Only a hint: the list is shown without it.
    api.listDamagedBooks(controller.signal).then(setDamaged).catch((cause: unknown) => {
      if (!isAbortError(cause)) console.warn('Asking for damaged books failed', toAppError(cause));
    });
    return () => controller.abort();
  }, [reloadToken, listVersion, failRecent]);

  const reloadRecent = useCallback(() => {
    setRecentStatus('loading');
    setReloadToken((token) => token + 1);
  }, []);

  const loadMore = useCallback(() => {
    if (isLoadingMore) return;
    setIsLoadingMore(true);
    setMoreError(null);
    api.listDocuments({ limit: RECENT_PAGE_SIZE, offset: recent.length }, actionsRef.current?.signal).then((page) => {
      setRecent((current) => [...current, ...page.items]);
      setTotal(page.total);
    }).catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      const error = toAppError(cause);
      console.error('More recent documents failed', error);
      setMoreError(error);
    }).finally(() => setIsLoadingMore(false));
  }, [isLoadingMore, recent.length]);

  const replaceBook = useCallback((book: DocumentSummary) => setRecent((current) => current.map((shown) => (shown.id === book.id ? book : shown))), []);

  return { recent, total, recentStatus, recentError, damaged, recentLoadedAt, isLoadingMore, moreError, reloadRecent, loadMore, replaceBook };
};
