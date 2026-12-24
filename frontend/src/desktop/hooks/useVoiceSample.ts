import { useCallback, useEffect, useState } from 'react';
import { api } from '../../api';
import { isAbortError } from '../../api/errors';
import { createClipPlayer } from '../../hooks/clipPlayer';
import type { ClipPlayer } from '../../hooks/clipPlayer';
import { groupVoices } from '../../utils/voices';
import type { SampleState } from '../components/SampleCard/SampleCard';

export interface VoiceSample {
  /** "Heart · American English"; empty until the voices are known. */
  voiceLabel: string;
  state: SampleState;
  /** The last try to play the sample failed; cleared by the next toggle. */
  failed: boolean;
  toggle: () => void;
}

/** Not the one that reads books: a sample may still be heard while a book is opened. */
let samplePlayer: ClipPlayer | null = null;

/** The default voice reading its sample line, for the "voice is ready" card. Asks for the voices once the engine is ready. */
export const useVoiceSample = (engineReady: boolean): VoiceSample => {
  const [voice, setVoice] = useState<{ id: string; label: string } | null>(null);
  const [state, setState] = useState<SampleState>('idle');
  const [failed, setFailed] = useState(false);
  const [player] = useState(() => (samplePlayer ??= createClipPlayer()));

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

  const stop = useCallback((hasFailed: boolean) => {
    player.empty();
    setState('idle');
    setFailed(hasFailed);
  }, [player]);
  useEffect(() => {
    const stopListening = player.listen({ onEnded: () => stop(false), onFailed: () => stop(true) });
    return () => {
      stopListening();
      player.empty();
    };
  }, [player, stop]);

  const toggle = useCallback(() => {
    if (state === 'playing') {
      stop(false);
      return;
    }
    if (voice === null || state === 'loading') return;
    setFailed(false);
    setState('loading');
    api.getVoiceSample(voice.id).then(async (blob) => {
      await new Promise<void>((resolve) => { player.put(blob, resolve); });
      await player.audio.play();
      setState('playing');
    }).catch((cause: unknown) => {
      console.error('Voice sample failed', cause);
      stop(true);
    });
  }, [state, voice, player, stop]);

  return { voiceLabel: voice?.label ?? '', state: engineReady ? state : 'engineLoading', failed: engineReady && failed, toggle };
};
