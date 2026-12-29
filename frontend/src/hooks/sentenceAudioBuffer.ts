import type { LectriceApi, SentenceAudioRequest, SentenceClip } from '../api/contract';
import type { DocumentId } from '../types/document';

interface Entry { controller: AbortController; promise: Promise<SentenceClip>; }

/** What the clips of a buffer have in common. For another sound make another buffer: the clips of this one are out of date then. */
export type ClipSound = Omit<SentenceAudioRequest, 'sentenceId' | 'rate'>;

/** Fetches sentence audio, and lets go of what is no longer wanted. Not React. */
export interface SentenceAudioBuffer {
  /** Repeated calls share one request. */
  get(sentenceId: number): Promise<SentenceClip>;
  /** Applies to requests made from now on. What is there already is kept: with another speed only its pause is a little off. */
  setRate(next: number): void;
  /** Aborts and forgets every entry not in `sentenceIds`. */
  keepOnly(sentenceIds: readonly number[]): void;
  clear(): void;
}

export const createSentenceAudioBuffer = (fetchAudio: LectriceApi['getSentenceAudio'], sound: ClipSound): SentenceAudioBuffer => {
  const entries = new Map<number, Entry>();
  let rate = 1;

  const get = (sentenceId: number): Promise<SentenceClip> => {
    const existing = entries.get(sentenceId);
    if (existing) return existing.promise;
    const controller = new AbortController();
    const entry: Entry = { controller, promise: fetchAudio({ ...sound, sentenceId, rate }, controller.signal) };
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

  const setRate = (next: number) => {
    rate = next;
  };

  return { get, setRate, keepOnly, clear };
};

/** Which sentence the audio element holds, of which document, from which buffer and retry round, and how long the pause at its end is. */
export interface LoadedAudio { documentId: DocumentId; buffer: SentenceAudioBuffer; sentenceId: number; reloadToken: number; pauseMs: number; }

/**
 * The element already holds this sentence, so a changed switch, prefetch window, voice or pause must not load it again (and stop it).
 * A new sound is heard from the next sentence on.
 */
export const holdsSentence = (loaded: LoadedAudio | null, documentId: DocumentId, sentenceId: number | null, reloadToken: number): boolean =>
  loaded !== null && loaded.documentId === documentId && loaded.sentenceId === sentenceId && loaded.reloadToken === reloadToken;
