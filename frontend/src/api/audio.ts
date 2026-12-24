import type { SentenceAudioRequest } from './contract';
import { requestBlob, requestVoid } from './client';
import type { DocumentId } from '../types/document';

export const getSentenceAudio = ({ documentId, sentenceId, voiceId, rate, readAloud }: SentenceAudioRequest, signal?: AbortSignal): Promise<Blob> => {
  const query = new URLSearchParams({ voice: voiceId, rate: String(rate), readSkipped: String(readAloud.skippedBlocks), readFootnotes: String(readAloud.footnotes) });
  return requestBlob(`/documents/${encodeURIComponent(documentId)}/sentences/${sentenceId}/audio?${query}`, { signal });
};

export const stopReadAhead = (documentId: DocumentId): Promise<void> => requestVoid(`/documents/${encodeURIComponent(documentId)}/read-ahead`, { method: 'DELETE' });
