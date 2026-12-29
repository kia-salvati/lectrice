import type { AppErrorName } from '../types/errors';

/** What can still be done for the same sentence. */
export type SentenceTry = 'tryAgain' | 'readBookAgain' | 'defaultVoice';
/** Why the voice stopped. `noServer` is the web page's alone: nobody answers. */
export type StopReason = 'voiceStopped' | 'noVoice' | 'noSound' | 'noServer' | 'noBook';

/** The voice stopped by itself, and nobody has asked for anything since. `detail`: the error in words, for people. */
export interface VoiceFailure { reason: StopReason; detail: string; }

export interface FailuresBefore {
  /** Done already for this sentence. */
  tried: readonly SentenceTry[];
  /** Sentences left out in a row. */
  leftOut: number;
}

export type FailureAnswer =
  | { does: SentenceTry; says: null }
  | { does: 'leaveOut'; says: 'sentenceLeftOut' }
  | { does: 'stop'; says: StopReason };

const MAX_FAILURES_IN_A_ROW = 3;

const stop = (says: StopReason): FailureAnswer => ({ does: 'stop', says });

/** The next sentence would fail the same way. */
const STOPS_AT_ONCE: Partial<Record<AppErrorName, StopReason>> = { SpeechEngineUnavailable: 'noVoice', ModelMissing: 'noVoice', SoundOutputFailed: 'noSound', NetworkError: 'noServer' };

/** The text on the page is no longer the server's. */
const IS_ABOUT_THE_BOOK: ReadonlySet<AppErrorName> = new Set(['SentenceNotFound', 'DocumentNotFound', 'DocumentDamaged']);

/** What happens when a sentence that is to be heard can't be. The phone has the same rule: `shared-cases/audio-errors.json`. */
export const answerToFailure = (failure: AppErrorName, { tried, leftOut }: FailuresBefore): FailureAnswer => {
  const reason = STOPS_AT_ONCE[failure];
  if (reason !== undefined) return stop(reason);
  if (failure === 'VoiceUnknown') return tried.includes('defaultVoice') ? stop('noVoice') : { does: 'defaultVoice', says: null };
  const cure: SentenceTry = IS_ABOUT_THE_BOOK.has(failure) ? 'readBookAgain' : 'tryAgain';
  if (!tried.includes(cure)) return { does: cure, says: null };
  return leftOut + 1 >= MAX_FAILURES_IN_A_ROW ? stop('voiceStopped') : { does: 'leaveOut', says: 'sentenceLeftOut' };
};
