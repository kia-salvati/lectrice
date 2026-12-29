import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import type { DocumentId, DocumentSummary } from '../types/document';

export interface UncountedBooks {
  /** This book is on the screen, and nobody has counted yet how much there is to hear. */
  want: (documentId: DocumentId) => void;
  /** The library is left: what waits isn't asked any more. */
  close: () => void;
}

/** Asked since the app started. Also those that can't be counted: they can't be the next time either. */
const asked = new Set<DocumentId>();

/** Has books of an older version counted, one after the other: the server reads a whole book for each, and a library may have hundreds. */
export const createUncountedBooks = (onCounted: (book: DocumentSummary) => void): UncountedBooks => {
  const waiting: DocumentId[] = [];
  const controller = new AbortController();
  const { signal } = controller;
  let isAsking = false;

  const askNext = async () => {
    if (isAsking) return;
    isAsking = true;
    for (let id = waiting.shift(); id !== undefined && !signal.aborted; id = waiting.shift()) {
      try {
        const book = await api.getDocumentSummary(id, signal);
        if (book.reading !== null) onCounted(book);
      } catch (cause) {
        asked.delete(id);
        if (!isAbortError(cause)) console.warn('Counting a book failed', toAppError(cause).name);
      }
    }
    isAsking = false;
  };

  const want = (documentId: DocumentId) => {
    if (asked.has(documentId)) return;
    asked.add(documentId);
    waiting.push(documentId);
    void askNext();
  };

  const close = () => {
    controller.abort();
    waiting.forEach((id) => asked.delete(id));
    waiting.length = 0;
  };

  return { want, close };
};
