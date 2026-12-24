import type { ReadAloud } from '../../types/document';
import { ExportPanel } from '../../components/ExportPanel/ExportPanel';
import { EXPORT_FORMAT_EXTENSION } from '../../config/constants';
import type { AudioExportState } from '../../hooks/useAudioExport';
import { exportPhase } from '../../utils/exportPhase';
import { safeFileName } from '../../utils/fileName';
import { exportTimeLeftText } from '../../utils/exportStatus';
import { formatTimeLeft } from '../../utils/time';
import type { ReaderShell } from './readerShell';

interface ReaderExportProps {
  documentTitle: string;
  exportState: AudioExportState;
  /** The next export's voice. */
  voiceName: string;
  /** The finished (or latest) job's voice. */
  fileVoiceName: string;
  readAloud: ReadAloud;
  canStart: boolean;
  onStart: () => void;
  bookSeconds: number;
  shell?: ReaderShell;
}

/** What opens in the panel's export section: the shell's own panel when there is a shell, else the web app's. */
export const ReaderExport = ({ documentTitle, exportState, voiceName, fileVoiceName, readAloud, canStart, onStart, bookSeconds, shell }: ReaderExportProps) => {
  if (shell) return shell.renderExportPanel({ exportState, voiceName, readAloud, fileVoiceName, canStart, onStart, bookSeconds });
  const job = exportState.job;
  const fileFormat = job?.format ?? exportState.format;
  return (
    <ExportPanel
      phase={exportPhase(job, exportState.isStarting)}
      format={exportState.format}
      onFormatChange={exportState.setFormat}
      fileFormat={fileFormat}
      fileVoiceName={fileVoiceName}
      sentencesDone={job?.sentencesDone ?? 0}
      sentencesTotal={job?.sentencesTotal ?? 0}
      timeLeftText={exportTimeLeftText(job, formatTimeLeft)}
      voiceName={voiceName}
      readAloud={readAloud}
      fileUrl={exportState.fileUrl}
      downloadName={safeFileName(`${job?.title ?? documentTitle} (${fileVoiceName}).${EXPORT_FORMAT_EXTENSION[fileFormat]}`)}
      errorMessage={exportState.error?.message ?? null}
      canStart={canStart}
      onStart={onStart}
      onCancel={exportState.cancel}
    />
  );
};
