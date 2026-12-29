import { useCallback, useEffect, useState, useSyncExternalStore } from 'react';
import type { HeardSample } from '../types/voice';
import type { PauseStyle } from '../utils/timeLeft';
import { samplesOfPage } from './samples';
import type { SampleOwner } from './samples';
import { useOneVoice } from './useOneVoice';

export interface VoiceSample {
  /** Null, too, while the sample of another list is heard. */
  heard: HeardSample | null;
  /** The last sample couldn't be made or played; null again with the next press. */
  failedVoiceId: string | null;
  /** This voice is heard, and the one before is over. Pressed again it stops. With `pauses` it says a title and three sentences. */
  toggle: (voiceId: string, pauses?: PauseStyle) => void;
  /** The same, but always from the start. */
  hear: (voiceId: string, pauses?: PauseStyle) => void;
}

/** Voices that say a sample, one at a time in the whole app. The heard book waits for them, and goes on however they end, also with the screen they stand on. */
export const useVoiceSample = (): VoiceSample => {
  const [samples] = useState(samplesOfPage);
  const [owner] = useState<SampleOwner>(() => ({}));
  const running = useSyncExternalStore(samples.subscribe, samples.running);
  const [failedVoiceId, setFailedVoiceId] = useState<string | null>(null);

  // Silent before the book may go on, which is the next hook's.
  useEffect(() => () => {
    if (samples.running()?.owner === owner) samples.stop();
  }, [samples, owner]);
  useOneVoice(running !== null, samples.stop);

  const hear = useCallback((voiceId: string, pauses?: PauseStyle) => {
    setFailedVoiceId(null);
    samples.hear({ owner, voiceId, pauses, onFailed: () => setFailedVoiceId(voiceId) });
  }, [samples, owner]);
  const toggle = useCallback((voiceId: string, pauses?: PauseStyle) => {
    const now = samples.running();
    if (now?.owner === owner && now.heard.voiceId === voiceId) samples.stop();
    else hear(voiceId, pauses);
  }, [samples, owner, hear]);

  return { heard: running?.owner === owner ? running.heard : null, failedVoiceId, toggle, hear };
};
