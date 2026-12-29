import type { AudioExport, ExportStatus } from '../types/api';
import { formatCount } from './numbers.ts';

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

/** Why an export waits for the reader although nobody paused it; null after a press on Pause. */
export const pauseReasonText = ({ pausedBy, error }: AudioExport): string | null => {
  if (pausedBy !== 'user' || error === null) return null;
  if (error === 'SpeechSynthesisFailed') return 'The voice could not read three sentences in a row.';
  return error === 'SpeechEngineUnavailable' ? 'The voice stopped.' : 'Something went wrong.';
};

/** About a finished export; null when nothing is missing. */
export const unreadText = ({ sentencesLeftOut = 0 }: AudioExport): string | null =>
  sentencesLeftOut === 0 ? null : `${formatCount(sentencesLeftOut)} ${sentencesLeftOut === 1 ? 'sentence' : 'sentences'} could not be read.`;

export const isInProgress = (job: AudioExport): boolean => IN_PROGRESS[job.status];
