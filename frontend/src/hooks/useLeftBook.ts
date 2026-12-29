import { useEffect, useRef } from 'react';
import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import type { DocumentId, DocumentSummary } from '../types/document';
import { placesSaved } from './savedPlaces';

/** Another book took over in the player: the list learns where the one before stands now. */
export const useLeftBook = (heardId: DocumentId | null, onRead: (book: DocumentSummary) => void): void => {
  const lastRef = useRef(heardId);
  useEffect(() => {
    const left = lastRef.current;
    lastRef.current = heardId;
    if (left === null || left === heardId) return;
    // Its place is sent when its playback goes, which is in the same moment.
    Promise.resolve().then(placesSaved).then(() => api.getDocumentSummary(left)).then(onRead).catch((cause: unknown) => {
      if (!isAbortError(cause)) console.warn('Reading where a book stands failed', toAppError(cause).name);
    });
  }, [heardId, onRead]);
};
