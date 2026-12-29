import type { AudioExport } from '../types/api';
import { ExportToast } from './components/ExportToast/ExportToast';
import type { ExportSaves } from './hooks/useExportSaves';
import { exportSeconds, formatDuration } from './utils/format';
import { unreadText, pauseReasonText } from '../utils/exportStatus';
import type { ToastPlacement } from '../utils/toastPlacement';

interface DesktopExportToastProps {
  job: AudioExport;
  saves: ExportSaves;
  placement: ToastPlacement;
  onDismiss: () => void;
  onOpenBook: () => void;
}

/** The toast for one export that ended: ready (then moving, saved, a failed save or reveal), stopped, or its file gone. */
export const DesktopExportToast = ({ job, saves, placement, onDismiss, onOpenBook }: DesktopExportToastProps) => {
  const base = { bookTitle: job.title, placement, onDismiss };
  if (job.status !== 'done') {
    const reason = job.pausedBy === 'storageFull' ? 'The disk is full.' : pauseReasonText(job) ?? "It couldn't continue.";
    return <ExportToast kind="stopped" reasonText={reason} onOpenBook={onOpenBook} {...base} />;
  }
  const seconds = exportSeconds(job);
  const durationText = seconds === null ? '' : formatDuration(seconds);
  const onSaveAs = () => saves.saveAs(job.id);
  const onReveal = () => saves.reveal(job.id);
  const save = saves.saveStateOf(job.id);
  switch (save.kind) {
    case 'moving':
      return <ExportToast kind="moving" durationText={durationText} {...base} />;
    case 'failed':
      return <ExportToast kind="saveFailed" storageFull={save.storageFull} onSaveAs={onSaveAs} onReveal={onReveal} {...base} />;
    case 'fileGone':
      return <ExportToast kind="fileGone" onOpenBook={onOpenBook} {...base} />;
    case 'revealFailed':
      return <ExportToast kind="revealFailed" onReveal={onReveal} {...base} />;
    case 'idle': {
      const savedPath = saves.savedPathOf(job);
      if (savedPath !== null) return <ExportToast kind="saved" durationText={durationText} path={savedPath} onReveal={onReveal} {...base} />;
      return <ExportToast kind="ready" durationText={durationText} unreadText={unreadText(job)} onSaveAs={onSaveAs} onReveal={onReveal} {...base} />;
    }
  }
};
