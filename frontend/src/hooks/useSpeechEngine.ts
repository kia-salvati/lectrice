import { useCallback, useEffect, useState } from 'react';
import { api } from '../api';
import { isAbortError } from '../api/errors';
import type { EngineState } from '../utils/playerStatus';

export interface SpeechEngine {
  state: EngineState;
  /** Names the engine; another one after a voice model was changed. Null: nobody knows yet whether there is one. */
  version: string | null;
  /** What there is to say about the engine is on its way: it is asked, or loaded again. `state` is that of before. */
  isComing: boolean;
  /** It is being loaded again because somebody asked for that. */
  isLoading: boolean;
  /** Loads it again; null where that isn't possible or needed. Nothing does it without being asked by a person: it takes seconds, and may fail again. */
  bring: (() => void) | null;
  /** The banner's "Try again", where the engine can't be loaded from here. */
  recheck: () => void;
  /** Asks again without a word: until the answer is there everything stays as it is. For an export that found no engine: that may be over by now. */
  checkAgain: () => void;
  /** The book that is read found no engine. */
  markUnavailable: () => void;
}

/** `loadAgain` resolves once the engine is loaded, or can't be; null: there is nothing to load it from.
 *  Another `version` asks again. Until the answer is there the state stays as it was: while the desktop changes the voice model, requests wait and don't fail. */
export const useSpeechEngine = (version: string | null, loadAgain: (() => Promise<void>) | null = null): SpeechEngine => {
  const [state, setState] = useState<EngineState>('checking');
  const [attempt, setAttempt] = useState(0);
  const [isLoading, setIsLoading] = useState(false);
  /** The question that was answered last. */
  const [answered, setAnswered] = useState<string | null>(null);
  const question = `${version} ${attempt}`;

  useEffect(() => {
    if (version === null) return;
    const controller = new AbortController();
    api.getHealth(controller.signal).then((health) => {
      setState(health.speechEngine);
      setAnswered(question);
    }).catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      console.error('Health check failed', cause);
      setState('unreachable');
      setAnswered(question);
    });
    return () => controller.abort();
  }, [question, version]);

  const checkAgain = useCallback(() => setAttempt((count) => count + 1), []);
  const recheck = useCallback(() => {
    setState('checking');
    checkAgain();
  }, [checkAgain]);

  const markUnavailable = useCallback(() => setState('failed'), []);

  const load = () => {
    if (loadAgain === null || isLoading) return;
    setIsLoading(true);
    loadAgain().finally(() => {
      // Together, so that nobody sees a moment in which nothing is on its way.
      setIsLoading(false);
      checkAgain();
    });
  };

  return { state, version, isComing: isLoading || answered !== question, isLoading, bring: loadAgain !== null && (state === 'failed' || state === 'unreachable') ? load : null, recheck, checkAgain, markUnavailable };
};
