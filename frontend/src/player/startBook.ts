import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import type { DocumentId, OpenedDocument } from '../types/document';
import { hearComing, heardDocument, listenTo, tellComing, tellComingPhase } from './playerStore';

interface StartBookArgs {
  documentId: DocumentId;
  /** It was heard to its end: it begins with its first sentence. */
  isFinished: boolean;
}

const firstSentenceId = ({ blocks }: OpenedDocument): number | null => blocks.find(({ sentences }) => sentences.length > 0)?.sentences[0].id ?? null;

/** ▶ at a book that isn't open. Its text is only fetched, never drawn, and the book that is heard is read on meanwhile. */
export const startBook = ({ documentId, isFinished }: StartBookArgs): void => {
  const atHand = heardDocument(documentId);
  if (atHand !== null) {
    listenTo(atHand, isFinished ? firstSentenceId(atHand) : null);
    return;
  }
  const controller = new AbortController();
  const { signal } = controller;
  tellComing({ documentId, phase: 'opening', error: null, giveUp: () => controller.abort() });
  // Beside the load, not before it, so an ordinary book begins no later.
  api.getDocumentSummary(documentId, signal).then(({ isOutdated }) => {
    if (isOutdated && !signal.aborted) tellComingPhase('updating');
  }).catch((cause: unknown) => {
    if (!isAbortError(cause)) console.warn('Reading the document summary failed', toAppError(cause).name);
  });
  api.getDocument(documentId, signal).then((document) => {
    if (!signal.aborted) hearComing(isFinished ? { ...document, lastSentenceId: null, listenedAt: null } : document);
  }).catch((cause: unknown) => {
    if (signal.aborted || isAbortError(cause)) return;
    const error = toAppError(cause);
    console.error('The book could not be opened to be heard', error.name);
    // The other question may still be open.
    controller.abort();
    tellComingPhase('failed', error);
  });
};
