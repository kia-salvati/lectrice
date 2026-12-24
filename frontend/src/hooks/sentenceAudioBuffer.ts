import type { LectriceApi } from '../api/contract';
import type { DocumentId, ReadAloud } from '../types/document';
import { TEXT_ONLY } from '../utils/readAloud.ts';

interface Entry { controller: AbortController; promise: Promise<Blob>; }

/** Fetches sentence audio, and lets go of what is no longer wanted. Not React: usePlayback owns one per document + voice. */
export interface SentenceAudioBuffer {
  /** Repeated calls share one request. */
  get(sentenceId: number): Promise<Blob>;
  /** Applies to requests made from now on. */
  setContext(next: AudioRequestContext): void;
  /** Aborts and forgets every entry not in `sentenceIds`. */
  keepOnly(sentenceIds: readonly number[]): void;
  clear(): void;
}

/** Sent with each request. Changing it needs no new buffer, because the audio itself doesn't change. */
export interface AudioRequestContext { rate: number; readAloud: ReadAloud; }

export const createSentenceAudioBuffer = (fetchAudio: LectriceApi['getSentenceAudio'], documentId: DocumentId, voiceId: string): SentenceAudioBuffer => {
  const entries = new Map<number, Entry>();
  let context: AudioRequestContext = { rate: 1, readAloud: TEXT_ONLY };

  const get = (sentenceId: number): Promise<Blob> => {
    const existing = entries.get(sentenceId);
    if (existing) return existing.promise;
    const controller = new AbortController();
    const entry: Entry = { controller, promise: fetchAudio({ documentId, sentenceId, voiceId, ...context }, controller.signal) };
    // A failed request must not stay cached, so the next get() tries again.
    entry.promise.catch(() => {
      if (entries.get(sentenceId) === entry) entries.delete(sentenceId);
    });
    entries.set(sentenceId, entry);
    return entry.promise;
  };

  const keepOnly = (sentenceIds: readonly number[]) => {
    for (const [sentenceId, entry] of entries) {
      if (sentenceIds.includes(sentenceId)) continue;
      entry.controller.abort();
      entries.delete(sentenceId);
    }
  };

  const clear = () => keepOnly([]);

  const setContext = (next: AudioRequestContext) => {
    context = next;
  };

  return { get, setContext, keepOnly, clear };
};

/** Which sentence the audio element holds, of which document, from which voice buffer and retry round. */
export interface LoadedAudio { documentId: DocumentId; buffer: SentenceAudioBuffer; sentenceId: number; reloadToken: number; }

/**
 * The element already holds this sentence, so a changed switch, prefetch window or voice must not load it again (and stop it).
 * A new voice is heard from the next sentence on.
 */
export const holdsSentence = (loaded: LoadedAudio | null, documentId: DocumentId, sentenceId: number | null, reloadToken: number): boolean =>
  loaded !== null && loaded.documentId === documentId && loaded.sentenceId === sentenceId && loaded.reloadToken === reloadToken;
