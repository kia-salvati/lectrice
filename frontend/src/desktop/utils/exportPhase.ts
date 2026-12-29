import type { ExportAwake } from '../commands/types';
import { readAloudText } from '../../utils/readAloud.ts';
import type { ReadAloud } from '../../types/document';
import type { AudioExport, PauseReason } from '../../types/api';
import type { DiskSpace } from '../../types/errors';
import { waitsToStart } from '../../utils/exportStatus.ts';
import { formatSpace } from './format.ts';

export type DesktopExportPhase = 'unavailable' | 'idle' | 'starting' | 'queued' | 'waitingForModel' | 'waitingForVoice' | 'running' | 'paused' | 'noSpace' | 'storageFull' | 'failed' | 'done' | 'moving' | 'saved' | 'saveFailed' | 'fileGone' | 'cancelled';

/** What happened after the file was ready: a move under way, a failed move, a reveal that found no file, or a file manager that didn't start. */
export type ExportSaveState = { kind: 'idle' } | { kind: 'moving' } | { kind: 'failed'; storageFull: boolean } | { kind: 'fileGone' } | { kind: 'revealFailed' };

/** A file manager that didn't start is told by the toast only; the panel keeps showing the file. */
const SAVE_PHASE: Record<ExportSaveState['kind'], DesktopExportPhase | null> = { idle: null, revealFailed: null, moving: 'moving', failed: 'saveFailed', fileGone: 'fileGone' };

const PAUSE_PHASE: Partial<Record<PauseReason, DesktopExportPhase>> = { user: 'paused', storageFull: 'storageFull', engineSwitch: 'waitingForVoice' };

/**
 * One phase for the desktop export panel. No exporter wins over everything; then a start in flight, or one refused for
 * lack of room; then the job. "Saved" is the job's own location (the core marks the move), so it survives closing the
 * reader. A pause by the system shows as stopped, as the web panel does.
 */
export const desktopExportPhase = (job: AudioExport | null, isStarting: boolean, save: ExportSaveState, exportAvailable: boolean, refusedForSpace = false): DesktopExportPhase => {
  if (!exportAvailable) return 'unavailable';
  if (isStarting) return 'starting';
  if (refusedForSpace) return 'noSpace';
  if (job === null) return 'idle';
  if (job.status === 'done') {
    const savePhase = SAVE_PHASE[save.kind];
    if (savePhase !== null) return savePhase;
    return job.location?.kind === 'shared' ? 'saved' : 'done';
  }
  if (job.waitingForEngine) return 'waitingForModel';
  if (waitsToStart(job)) return 'queued';
  if (job.status === 'paused') return (job.pausedBy === null ? null : PAUSE_PHASE[job.pausedBy]) ?? 'failed';
  return job.status;
};

/** "Heart voice · Fast · code and tables: cue only, footnotes: not read · about 8 h of audio"; what isn't known, without a voice or without the text of the book, is left out. */
export const exportChoicesText = ({ voiceName, modelName, readAloud, durationText }: { voiceName: string; modelName: string; readAloud: ReadAloud; durationText: string }): string =>
  [voiceName && `${voiceName} voice`, modelName, readAloudText(readAloud), durationText && `about ${durationText} of audio`].filter(Boolean).join(' · ');

/** Why an export was refused before it started, and what to do. */
export const noSpaceText = (space: DiskSpace | null): string =>
  space === null
    ? "There isn't enough free space to export this book. Free up space, then try again."
    : `There isn't enough free space to export this book. Making it needs about ${formatSpace(space.neededBytes)} on this drive, and ${formatSpace(space.freeBytes)} is free. Free up space, then try again.`;

/** What is said about the computer's sleep while an export runs. Silence where nothing can be promised. */
export const awakeText = (awake: ExportAwake | null): string | null => {
  if (awake === 'awake') return 'The computer stays awake until this is done, while it is plugged in.';
  if (awake === 'onBattery') return 'On battery the computer may fall asleep. The export goes on when it wakes up.';
  return null;
};
