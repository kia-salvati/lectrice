import type { AudioExport, ExportStatus } from '../types/api';

const IN_PROGRESS: Record<ExportStatus, boolean> = { queued: true, running: true, paused: false, done: false, failed: false, cancelled: false };

export const isStatusInProgress = (status: ExportStatus): boolean => IN_PROGRESS[status];

/** Running, and nothing of it is made yet because other speech goes first. Later on its progress says more than "Waiting to start…". */
export const waitsToStart = (job: AudioExport): boolean => job.waitingForOtherSpeech && job.sentencesDone === 0;

/** Beside the progress. While other speech goes first, no time passes for the export. */
export const exportTimeLeftText = (job: AudioExport | null, format: (seconds: number) => string): string | null => {
  if (job === null) return null;
  if (job.waitingForOtherSpeech) return 'Waiting…';
  return job.estimatedSecondsLeft === null ? null : format(job.estimatedSecondsLeft);
};

export const isInProgress = (job: AudioExport): boolean => IN_PROGRESS[job.status];
