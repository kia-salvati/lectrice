import { useVoiceSample } from '../../../player/useVoiceSample';
import type { VoiceSample } from '../../../player/useVoiceSample';
import { useDefaultVoice } from '../../hooks/useDefaultVoice';
import { SampleCard } from './SampleCard';
import type { SampleState } from './SampleCard';

const sampleState = (heard: VoiceSample['heard']): SampleState => {
  if (heard === null) return 'idle';
  return heard.isPlaying ? 'playing' : 'loading';
};

/** The first voice of a new model says its sentence. `isStarting`: the engine isn't ready yet. */
export const DefaultVoiceSample = ({ isStarting }: { isStarting: boolean }) => {
  const voice = useDefaultVoice(!isStarting);
  const { heard, failedVoiceId, toggle } = useVoiceSample();
  return (
    <SampleCard
      voiceLabel={voice?.label ?? ''}
      state={isStarting ? 'engineLoading' : sampleState(heard)}
      failed={!isStarting && failedVoiceId !== null}
      onToggle={() => {
        if (voice !== null) toggle(voice.id);
      }}
    />
  );
};
