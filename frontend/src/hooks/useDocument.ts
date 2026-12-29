import { useCallback, useEffect, useState } from 'react';
import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import type { AppError } from '../api/errors';
import type { DocumentId, OpenedDocument } from '../types/document';

export interface DocumentLoad {
  document: OpenedDocument | null;
  status: 'loading' | 'ready' | 'failed';
  /** While loading: the book was cleaned by an older Lectrice and is being cleaned again, which takes seconds. */
  isUpdating: boolean;
  error: AppError | null;
  retry: () => void;
}

/** Loads one document with its saved position, unless it is `atHand` when the page opens. The caller remounts it (key) when the id changes. */
export const useDocument = (documentId: DocumentId, atHand: OpenedDocument | null): DocumentLoad => {
  const [document, setDocument] = useState(atHand);
  const [isAtHand] = useState(atHand !== null);
  const [status, setStatus] = useState<DocumentLoad['status']>(isAtHand ? 'ready' : 'loading');
  const [isUpdating, setIsUpdating] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (isAtHand) return;
    const controller = new AbortController();
    api.getDocument(documentId, controller.signal).then((opened) => {
      setDocument(opened);
      setStatus('ready');
    }).catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      const appError = toAppError(cause);
      console.error('Opening document failed', appError);
      setError(appError);
      setStatus('failed');
    });
    // Asked beside the load, not before it, so an ordinary book opens no later.
    api.getDocumentSummary(documentId, controller.signal).then((overview) => setIsUpdating(overview.isOutdated)).catch((cause: unknown) => {
      if (!isAbortError(cause)) console.warn('Reading the document summary failed', toAppError(cause));
    });
    return () => controller.abort();
  }, [documentId, isAtHand, attempt]);

  const retry = useCallback(() => {
    setStatus('loading');
    setError(null);
    setAttempt((count) => count + 1);
  }, []);

  return { document, status, isUpdating, error, retry };
};
