import type { AudioExportState } from '../../hooks/useAudioExport';
import type { Speech } from '../../player/useSpeech';
import type { ReadAloud } from '../../types/document';
import type { PauseStyle } from '../../utils/timeLeft';
import type { ExportPanelContext } from './readerShell';

interface ExportContextArgs { exportState: AudioExportState; speech: Speech; readAloud: ReadAloud; pauses: PauseStyle; bookSeconds: number | null; }

/** A book's export with the voice and settings of now. */
export const exportContext = ({ exportState, speech: { engine, voices }, readAloud, pauses, bookSeconds }: ExportContextArgs): ExportPanelContext => {
  const voiceId = voices.selectedVoiceId;
  const nameOf = (voice: string | null): string => (voice === null ? '' : voices.voices.find((candidate) => candidate.id === voice)?.name ?? voice);
  return {
    exportState,
    voiceName: nameOf(voiceId),
    fileVoiceName: nameOf(exportState.job?.voiceId ?? voiceId),
    readAloud,
    canStart: engine.state === 'ready' && voiceId !== null,
    onStart: () => {
      if (voiceId !== null) exportState.start(voiceId, readAloud, pauses);
    },
    bookSeconds,
  };
};
