import { useEffect, useState } from 'react';
import { api } from '../../api';
import { isAbortError } from '../../api/errors';
import { groupVoices } from '../../utils/voices';

/** `label`: "Heart · American English" */
export interface DefaultVoice { id: string; label: string; }

/** The voice a new model begins with. Asks once the engine is ready; null until it is known. */
export const useDefaultVoice = (engineReady: boolean): DefaultVoice | null => {
  const [voice, setVoice] = useState<DefaultVoice | null>(null);
  useEffect(() => {
    if (!engineReady) return;
    const controller = new AbortController();
    api.listVoices(controller.signal).then((list) => {
      const group = groupVoices(list.voices).find((candidate) => candidate.voices.some((member) => member.id === list.defaultVoiceId));
      const chosen = group?.voices.find((member) => member.id === list.defaultVoiceId);
      if (group && chosen) setVoice({ id: chosen.id, label: `${chosen.name} · ${group.label}` });
    }).catch((cause: unknown) => {
      if (!isAbortError(cause)) console.error('Voice list failed', cause);
    });
    return () => controller.abort();
  }, [engineReady]);
  return voice;
};
