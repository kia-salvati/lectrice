import { useEffect, useState } from 'react';
import type { RefObject } from 'react';
import { api } from '../../api';
import { isAbortError } from '../../api/errors';
import type { DocumentId } from '../../types/document';

export type FigureImageState = { status: 'waiting' } | { status: 'ready'; url: string } | { status: 'failed' };

/** Loading starts about one window height before the figure scrolls into view. */
const NEAR_VIEW_MARGIN = '100% 0px';

const WAITING: FigureImageState = { status: 'waiting' };

/**
 * A figure's picture as an object URL (the desktop app has no HTTP origin an <img> could load from).
 * Nothing is fetched until `targetRef` comes near the view; the URL is revoked when the figure unmounts.
 */
export const useFigureImage = (documentId: DocumentId, imageId: string, targetRef: RefObject<Element | null>): FigureImageState => {
  const [isNear, setIsNear] = useState(false);
  const [state, setState] = useState<FigureImageState>(WAITING);

  useEffect(() => {
    const target = targetRef.current;
    if (!target) return;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      setIsNear(true);
      observer.disconnect();
    }, { rootMargin: NEAR_VIEW_MARGIN });
    observer.observe(target);
    return () => observer.disconnect();
  }, [targetRef]);

  useEffect(() => {
    if (!isNear) return;
    const controller = new AbortController();
    let url: string | null = null;
    api.getDocumentImage(documentId, imageId, controller.signal).then((blob) => {
      if (controller.signal.aborted) return;
      url = URL.createObjectURL(blob);
      setState({ status: 'ready', url });
    }).catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      console.error('Figure image failed', cause);
      setState({ status: 'failed' });
    });
    return () => {
      controller.abort();
      if (url !== null) URL.revokeObjectURL(url);
      setState(WAITING);
    };
  }, [documentId, imageId, isNear]);

  return state;
};
