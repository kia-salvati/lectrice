import { useCallback, useEffect, useState } from 'react';
import { api } from '../api';
import { isAbortError } from '../api/errors';
import type { VoiceList } from '../types/api';
import type { Voice } from '../types/voice';
import { voiceToUse } from '../utils/voices';
import { voiceSetting } from './settings';
import { useStoredSetting } from './storedSetting';

export interface Voices {
  voices: Voice[];
  status: 'loading' | 'ready' | 'failed';
  /** The voice picked last, in any book; the server's default until there is one. Null until loaded: nothing plays or exports before then. */
  selectedVoiceId: string | null;
  selectVoice: (voiceId: string) => void;
  /** Asks for the list again after it failed. */
  retry: () => void;
}

/** One array for every render, so what is computed from it isn't computed again. */
const NO_VOICES: Voice[] = [];

export const useVoices = (): Voices => {
  const [list, setList] = useState<VoiceList | null>(null);
  const [status, setStatus] = useState<Voices['status']>('loading');
  const [pickedVoiceId, selectVoice] = useStoredSetting(voiceSetting);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    api.listVoices(controller.signal).then((loaded) => {
      setList(loaded);
      setStatus('ready');
    }).catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      console.error('Voice list failed', cause);
      setStatus('failed');
    });
    return () => controller.abort();
  }, [attempt]);

  const retry = useCallback(() => {
    setStatus('loading');
    setAttempt((count) => count + 1);
  }, []);

  return { voices: list?.voices ?? NO_VOICES, status, selectedVoiceId: list && voiceToUse(list, pickedVoiceId), selectVoice, retry };
};
