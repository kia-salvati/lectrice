import { useMemo } from 'react';
import { VoicesPopover } from '../../components/PlayerPopover/VoicesPopover';
import { VoiceList } from '../../components/VoiceList/VoiceList';
import type { Voices } from '../../hooks/useVoices';
import { useVoiceSample } from '../../player/useVoiceSample';
import { groupVoices } from '../../utils/voices';

interface ReaderVoicesProps {
  id: string;
  voices: Voices;
  offers: React.ReactNode;
  onBack: () => void;
}

/** The list of voices in the ⋯ panel's place. A sample ends with it, and the book goes on. */
export const ReaderVoices = ({ id, voices: { voices, selectedVoiceId, selectVoice }, offers, onBack }: ReaderVoicesProps) => {
  const sample = useVoiceSample();
  const groups = useMemo(() => groupVoices(voices), [voices]);
  return (
    <VoicesPopover id={id} offers={offers} onBack={onBack}>
      <VoiceList groups={groups} usedVoiceId={selectedVoiceId ?? ''} onUse={selectVoice} heard={sample.heard} failedVoiceId={sample.failedVoiceId} onToggleSample={sample.toggle} />
    </VoicesPopover>
  );
};
