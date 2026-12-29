import type { AudioExport, ExportStatus } from '../../types/api';
import { isStatusInProgress, pauseReasonText } from '../../utils/exportStatus.ts';
import type { DocumentId } from '../../types/document';
import type { ExportSaveState } from './exportPhase';

export type ExportToastKind = 'ready' | 'stopped';

/** A finished export is "ready"; one a full disk or an error stopped is "stopped". A press on Pause, a pause that ends by itself, and cancels say nothing. */
export const toastKindOf = (job: AudioExport): ExportToastKind | null => {
  if (job.status === 'done') return 'ready';
  if (job.status === 'failed' || (job.status === 'paused' && (job.pausedBy === 'storageFull' || pauseReasonText(job) !== null))) return 'stopped';
  return null;
};

/**
 * The exports that ended since the last look: they were in progress then, or didn't exist yet. The first look
 * (`previous` null) only learns what is there, so old exports never pop up at start.
 */
export const newlyEnded = (previous: ReadonlyMap<string, ExportStatus> | null, current: readonly AudioExport[]): AudioExport[] => {
  if (previous === null) return [];
  return current.filter((job) => {
    const before = previous.get(job.id);
    return toastKindOf(job) !== null && (before === undefined || isStatusInProgress(before));
  });
};

/** The same exports with the names `jobs` has for them; the same array when none is different. */
export const withTitlesOf = (jobs: readonly AudioExport[], shown: readonly AudioExport[]): readonly AudioExport[] => {
  const titles = new Map(jobs.map((job) => [job.id, job.title]));
  const isOld = (job: AudioExport) => titles.has(job.id) && titles.get(job.id) !== job.title;
  return shown.some(isOld) ? shown.map((job) => ({ ...job, title: titles.get(job.id) ?? job.title })) : shown;
};

/** The open ⋯ panel of the export's book says the same as the toast, except that a file manager didn't start. */
export const isToldInPanel = (job: AudioExport, bookInPanel: DocumentId | null, save: ExportSaveState): boolean => job.documentId === bookInPanel && save.kind !== 'revealFailed';
