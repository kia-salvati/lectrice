import { useSpeechEngine } from '../hooks/useSpeechEngine';
import type { SpeechEngine } from '../hooks/useSpeechEngine';
import { useVoices } from '../hooks/useVoices';
import type { Voices } from '../hooks/useVoices';

/** What makes the sound. The app holds it above the pages, for the player and for every page. */
export interface Speech { engine: SpeechEngine; voices: Voices; }

/** Another `engineVersion` is another voice model; null: it isn't known yet whether there is one. `loadAgain`: for a voice that was lost, see `useSpeechEngine`. */
export const useSpeech = (engineVersion: string | null, loadAgain: (() => Promise<void>) | null = null): Speech => {
  const voices = useVoices(engineVersion);
  const loadWithVoices = loadAgain && (async () => {
    await loadAgain();
    // Nobody could name them without an engine.
    if (voices.status === 'failed') voices.retry();
  });
  return { engine: useSpeechEngine(engineVersion, loadWithVoices), voices };
};
