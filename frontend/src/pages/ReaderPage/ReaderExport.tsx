import { ExportPanel } from '../../components/ExportPanel/ExportPanel';
import { EXPORT_FORMAT_EXTENSION } from '../../config/constants';
import { exportPhase } from '../../utils/exportPhase';
import { safeFileName } from '../../utils/fileName';
import { exportTimeLeftText, unreadText, pauseReasonText } from '../../utils/exportStatus';
import { formatTimeLeft } from '../../utils/time';
import type { ExportPanelContext, ReaderShell } from './readerShell';

interface ReaderExportProps {
  documentTitle: string;
  context: ExportPanelContext;
  shell?: ReaderShell;
}

/** What opens in the panel's export section: the shell's own panel when there is a shell, else the web app's. */
export const ReaderExport = ({ documentTitle, context, shell }: ReaderExportProps) => {
  if (shell) return shell.renderExportPanel(context);
  const { exportState, voiceName, fileVoiceName, readAloud, canStart, onStart } = context;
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
      pauseReason={job && pauseReasonText(job)}
      unreadText={job && unreadText(job)}
      timeLeftText={exportTimeLeftText(job, formatTimeLeft)}
      voiceName={voiceName}
      readAloud={readAloud}
      fileUrl={exportState.fileUrl}
      downloadName={safeFileName(`${job?.title ?? documentTitle} (${fileVoiceName}).${EXPORT_FORMAT_EXTENSION[fileFormat]}`)}
      errorMessage={exportState.error?.message ?? null}
      canStart={canStart}
      onStart={onStart}
      onContinue={exportState.resume}
      onCancel={exportState.cancel}
    />
  );
};
