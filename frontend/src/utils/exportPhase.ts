import type { AudioExport } from '../types/api';
import { waitsToStart } from './exportStatus.ts';

export type ExportPhase = 'idle' | 'starting' | 'queued' | 'running' | 'paused' | 'waitingForVoice' | 'done' | 'failed' | 'cancelled';

/** One phase for the export panel: a start request in flight wins, then the job's own status. One that the voice paused
 * says so; any other pause shows as stopped, and "Try again" continues it from its finished parts. */
export const exportPhase = (job: AudioExport | null, isStarting: boolean): ExportPhase => {
  if (isStarting) return 'starting';
  if (job === null) return 'idle';
  if (job.status === 'paused') return job.pausedBy === 'user' ? 'paused' : job.pausedBy === 'engineSwitch' ? 'waitingForVoice' : 'failed';
  if (waitsToStart(job)) return 'queued';
  return job.status;
};
