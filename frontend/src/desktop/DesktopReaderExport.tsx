import { useEffect } from 'react';
import { ApiError } from '../api/errors';
import type { ExportPanelContext } from '../pages/ReaderPage/readerShell';
import type { AudioExport } from '../types/api';
import type { ExportAwake, ModelStatus } from './commands/types';
import { DesktopExportPanel } from './components/ExportPanel/DesktopExportPanel';
import type { ExportAvailabilityState } from './hooks/useExportAvailability';
import type { ExportSaves } from './hooks/useExportSaves';
import { awakeText, desktopExportPhase } from './utils/exportPhase';
import type { ExportSaveState } from './utils/exportPhase';
import { exportTimeLeftText, isInProgress, unreadText, pauseReasonText } from '../utils/exportStatus';
import { exportSeconds, formatApproxTimeLeft, formatDuration } from './utils/format';

interface DesktopReaderExportProps {
  context: ExportPanelContext;
  status: ModelStatus;
  saves: ExportSaves;
  exporter: ExportAvailabilityState;
  awake: ExportAwake | null;
  /** The book's export is under way: the toast should watch for its end. */
  onExportActive: () => void;
}

const NOTHING_SAVED: ExportSaveState = { kind: 'idle' };

/** The job as the panel shows it: a file saved in this session counts as saved before the job is read again. */
const withSavedPath = (job: AudioExport, savedPath: string | null): AudioExport =>
  savedPath === null || job.location?.kind === 'shared' ? job : { ...job, location: { kind: 'shared', uri: savedPath } };

/** The export section of a book on the desktop, in the reader's panel and in the library's dialog: the web hook's job, plus Save as…, Show in folder and the ffmpeg check. */
export const DesktopReaderExport = ({ context, status, saves, exporter, awake, onExportActive }: DesktopReaderExportProps) => {
  const { exportState } = context;
  const job = exportState.job;
  const savedPath = job === null ? null : saves.savedPathOf(job);
  const save = job === null ? NOTHING_SAVED : saves.saveStateOf(job.id);
  const { error } = exportState;
  const missingSpace = error instanceof ApiError ? error.diskSpace : null;
  const phase = desktopExportPhase(job === null ? null : withSavedPath(job, savedPath), exportState.isStarting, save, exporter.availability.available, missingSpace !== null);

  const isActive = job !== null && isInProgress(job);
  useEffect(() => {
    if (isActive) onExportActive();
  }, [isActive, onExportActive]);

  // A waiting export names the model it was made with; everything else the model in use.
  const jobBundle = job === null ? undefined : status.bundles.find((bundle) => bundle.usedByExports.some((use) => use.exportId === job.id));
  const activeBundle = status.bundles.find((bundle) => bundle.active);
  const modelName = (phase === 'waitingForModel' ? jobBundle : activeBundle)?.displayName ?? '';
  const fileBytes = job?.fileBytes ?? null;
  const seconds = (job === null ? null : exportSeconds(job)) ?? context.bookSeconds;
  const durationText = seconds === null ? '' : formatDuration(seconds);

  return (
    <DesktopExportPanel
      phase={phase}
      unavailableReason={exporter.availability.available ? null : exporter.availability.reason}
      isCheckingExporter={exporter.isChecking}
      onCheckAgain={exporter.checkAgain}
      voiceName={context.voiceName}
      modelName={modelName}
      readAloud={context.readAloud}
      durationText={durationText}
      fileVoiceName={context.fileVoiceName}
      fileBytes={fileBytes}
      sentencesDone={job?.sentencesDone ?? 0}
      sentencesTotal={job?.sentencesTotal ?? 0}
      pauseReason={job && pauseReasonText(job)}
      unreadText={job && unreadText(job)}
      timeLeftText={exportTimeLeftText(job, formatApproxTimeLeft)}
      awakeText={awakeText(awake)}
      savedPath={savedPath}
      saveFailedStorageFull={save.kind === 'failed' && save.storageFull}
      missingSpace={missingSpace}
      errorMessage={missingSpace === null ? error?.message ?? null : null}
      canStart={context.canStart}
      onStart={context.onStart}
      onPause={exportState.pause}
      onContinue={exportState.resume}
      onCancel={exportState.cancel}
      onSaveAs={() => job && saves.saveAs(job.id)}
      onReveal={() => job && saves.reveal(job.id)}
    />
  );
};
