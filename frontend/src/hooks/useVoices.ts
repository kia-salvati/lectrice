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
  /** The list is on its way; `status` is that of the one before. */
  isComing: boolean;
  /** The voice picked last, in any book; the server's default until there is one. Null until loaded: nothing plays or exports before then. */
  selectedVoiceId: string | null;
  selectVoice: (voiceId: string) => void;
  /** The model doesn't have this voice, whatever the list said: the default one is used until there is another model. */
  markUnknown: (voiceId: string) => Promise<void>;
  /** Asks for the list again after it failed. */
  retry: () => void;
}

/** One array for every render, so what is computed from it isn't computed again. */
const NO_VOICES: Voice[] = [];

/** Another `engineVersion` asks for the list again; the one before is good until then. */
export const useVoices = (engineVersion: string | null): Voices => {
  const [list, setList] = useState<VoiceList | null>(null);
  const [status, setStatus] = useState<Voices['status']>('loading');
  const [pickedVoiceId, selectVoice] = useStoredSetting(voiceSetting);
  const [attempt, setAttempt] = useState(0);
  const [answered, setAnswered] = useState<string | null>(null);
  const question = `${engineVersion} ${attempt}`;
  const [unknownVoiceId, setUnknownVoiceId] = useState<string | null>(null);

  useEffect(() => {
    if (engineVersion === null) return;
    const controller = new AbortController();
    api.listVoices(controller.signal).then((loaded) => {
      setList(loaded);
      setUnknownVoiceId(null);
      setStatus('ready');
      setAnswered(question);
    }).catch((cause: unknown) => {
      if (isAbortError(cause)) return;
      console.error('Voice list failed', cause);
      setStatus('failed');
      setAnswered(question);
    });
    return () => controller.abort();
  }, [question, engineVersion]);

  const retry = useCallback(() => {
    setStatus('loading');
    setAttempt((count) => count + 1);
  }, []);

  const markUnknown = useCallback(async (voiceId: string) => {
    // The model may have been changed since the list was read.
    const fresh = await api.listVoices().catch((cause: unknown) => {
      console.warn('Voice list failed', cause);
      return null;
    });
    if (fresh !== null) setList(fresh);
    setUnknownVoiceId(voiceId);
  }, []);

  const pickable = pickedVoiceId === unknownVoiceId ? null : pickedVoiceId;
  return { voices: list?.voices ?? NO_VOICES, status, isComing: answered !== question, selectedVoiceId: list && voiceToUse(list, pickable), selectVoice, markUnknown, retry };
};
