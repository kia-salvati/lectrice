import { useCallback, useEffect, useState } from 'react';
import { api } from '../../api';
import { ClientError, isAbortError, toAppError } from '../../api/errors';
import type { AppError } from '../../api/errors';
import type { PageImageSize } from '../../types/api';
import type { DocumentId } from '../../types/document';

/** Leafing with a held key asks only for the page it stops at: every page starts a program of its own on the server. */
const LEAF_PAUSE_MS = 150;
/** By then it isn't the page itself that takes so long. */
const BUSY_AFTER_MS = 3000;

export type PagePicture =
  /** `isBusy`: the server reads another PDF or draws pictures, and this page waits for its turn. */
  | { status: 'loading'; isBusy: boolean }
  | { status: 'ready'; url: string; ratio: number }
  | { status: 'failed'; error: AppError };

const LOADING: PagePicture = { status: 'loading', isBusy: false };

/** Width over height, once the picture is ready to be shown without a flash. */
const ratioOf = async (url: string): Promise<number> => {
  const image = new Image();
  image.src = url;
  try {
    await image.decode();
  } catch (cause) {
    throw new ClientError('UnexpectedResponse', { cause });
  }
  return image.naturalWidth / image.naturalHeight;
};

/** One page of the PDF, drawn by the server while this is on screen; leaving it cancels the drawing. `size` null asks for nothing. */
export const usePagePicture = (documentId: DocumentId, pageIndex: number, size: PageImageSize | null): { picture: PagePicture; retry: () => void } => {
  const [picture, setPicture] = useState<PagePicture>(LOADING);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (size === null) return;
    const controller = new AbortController();
    const { signal } = controller;
    let url: string | null = null;
    const load = async () => {
      const blob = await api.getPageImage(documentId, pageIndex, size, signal);
      if (signal.aborted) return;
      url = URL.createObjectURL(blob);
      const ratio = await ratioOf(url);
      if (!signal.aborted) setPicture({ status: 'ready', url, ratio });
    };
    const start = setTimeout(() => {
      load().catch((cause: unknown) => {
        if (signal.aborted || isAbortError(cause)) return;
        console.error('Page picture failed', cause);
        setPicture({ status: 'failed', error: toAppError(cause) });
      });
    }, LEAF_PAUSE_MS);
    const busy = setTimeout(() => setPicture((shown) => (shown.status === 'loading' ? { status: 'loading', isBusy: true } : shown)), BUSY_AFTER_MS);
    return () => {
      controller.abort();
      clearTimeout(start);
      clearTimeout(busy);
      if (url !== null) URL.revokeObjectURL(url);
      setPicture(LOADING);
    };
  }, [documentId, pageIndex, size, attempt]);

  const retry = useCallback(() => setAttempt((count) => count + 1), []);
  return { picture, retry };
};
