import type { SentenceAudioRequest, SentenceClip } from './contract';
import { requestCancellableBlobWithHeaders, requestVoid } from './client';
import type { DocumentId } from '../types/document';

const PAUSE_HEADER = 'x-pause-ms';

const pauseIn = (headers: Headers): number => {
  const ms = Number(headers.get(PAUSE_HEADER));
  return Number.isFinite(ms) ? Math.max(0, ms) : 0;
};

export const getSentenceAudio = async ({ documentId, sentenceId, voiceId, rate, readAloud, pauses, clipGapMs }: SentenceAudioRequest, signal?: AbortSignal): Promise<SentenceClip> => {
  const query = new URLSearchParams({ voice: voiceId, rate: String(rate), readSkipped: String(readAloud.skippedBlocks), readFootnotes: String(readAloud.footnotes), pauses, gap: String(clipGapMs) });
  const { blob, headers } = await requestCancellableBlobWithHeaders(`/documents/${encodeURIComponent(documentId)}/sentences/${sentenceId}/audio?${query}`, {}, signal);
  return { audio: blob, pauseMs: pauseIn(headers) };
};

export const stopReadAhead = (documentId: DocumentId): Promise<void> => requestVoid(`/documents/${encodeURIComponent(documentId)}/read-ahead`, { method: 'DELETE' });
