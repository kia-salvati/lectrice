// Extensions spelled out: `node --test` runs this file directly, without a bundler.
import { INTERNAL_ERROR, isRegistryErrorName } from '../../config/errorRegistry.ts';
import type { ErrorBody } from '../../types/errors.ts';
import { readErrorBody } from '../../utils/errorBody.ts';
import { DesktopError } from './errors.ts';
import type { DesktopOs, ExportAvailability, ExportUse, FailedSwitch, MemoryShortage, ModelBundleId, ModelStatus, ModelTransfer, ModelVariant, TransferErrorName, TransferSource, TransferStep, VoiceTroubleReason, WaitReason } from './types.ts';

/*
 * What the desktop shell sends over IPC (lectrice-desktop's `docs/2026-10-24-desktop-model-contract.md`), and the
 * mapping to the UI's types. Kept apart from `./tauri.ts` so it can be tested without Tauri.
 */

interface BundleDto {
  id: ModelBundleId;
  variant: ModelVariant;
  name: string;
  modelName: string;
  buildName: string;
  archiveName: string;
  folderName: string;
  voiceCount: number;
  downloadBytes: number;
  installedBytes: number;
  installed: boolean;
  active: boolean;
  usedByExports: ExportUse[];
}

type EngineDto =
  | { state: 'missing' }
  | { state: 'loading' | 'ready'; bundleId: ModelBundleId | null }
  | { state: 'failed'; bundleId: ModelBundleId | null; error: ErrorBody; reason?: string; memory: MemoryShortage | null };

interface ProgressDto { bundleId: ModelBundleId; bytesDone: number; bytesTotal: number; }

type DownloadDto =
  | { state: 'idle' }
  | ({ state: 'starting' } & ProgressDto)
  | ({ state: 'downloading'; bytesPerSecond: number | null; secondsLeft: number | null; retrying: boolean } & ProgressDto)
  | ({ state: 'paused' } & ProgressDto)
  | ({ state: 'waitingForNetwork'; retryInSeconds: number; reason: WaitReason } & ProgressDto)
  | { state: 'checking'; bundleId: ModelBundleId | null; source: TransferSource }
  | { state: 'unpacking'; bundleId: ModelBundleId; source: TransferSource }
  | { state: 'failed'; bundleId: ModelBundleId | null; source: TransferSource; step: TransferStep; error: ErrorBody }
  | { state: 'noSpace'; bundleId: ModelBundleId; source: TransferSource; neededBytes: number; freeBytes: number }
  | { state: 'alreadyInstalled'; bundleId: ModelBundleId };

export interface ModelStatusDto {
  bundles: BundleDto[];
  engine: EngineDto;
  failedSwitch: FailedSwitch | null;
  download: DownloadDto;
  freeBytes: number | null;
  setupDismissed: boolean;
}

export interface ExportAvailabilityDto { available: boolean; problem: 'notFound' | 'notRunnable' | 'missingComponents' | null; }

const SHOWN_ERRORS: readonly TransferErrorName[] = ['ModelDownloadFailed', 'ModelChecksumMismatch', 'StorageFull', 'StorageFailed', 'FileUnreadable'];
/** What the screens say for an error they have no line of their own for (an internal error); the failed step is named beside it. */
const FALLBACK_ERROR: Record<TransferSource, TransferErrorName> = { download: 'ModelDownloadFailed', import: 'StorageFailed' };

const transferError = (name: string, source: TransferSource): TransferErrorName => SHOWN_ERRORS.find((shown) => shown === name) ?? FALLBACK_ERROR[source];

const toTransfer = (download: DownloadDto): ModelTransfer => {
  switch (download.state) {
    case 'idle':
      return { kind: 'none' };
    case 'starting':
      return { kind: 'starting', bundleId: download.bundleId };
    case 'downloading': {
      const progress = { bundleId: download.bundleId, doneBytes: download.bytesDone, totalBytes: download.bytesTotal };
      return download.retrying ? { kind: 'retrying', ...progress } : { kind: 'downloading', bytesPerSecond: download.bytesPerSecond, ...progress };
    }
    case 'paused':
      return { kind: 'paused', bundleId: download.bundleId, doneBytes: download.bytesDone, totalBytes: download.bytesTotal };
    case 'waitingForNetwork':
      return { kind: 'waitingForNetwork', retryInSeconds: download.retryInSeconds, reason: download.reason, bundleId: download.bundleId, doneBytes: download.bytesDone, totalBytes: download.bytesTotal };
    case 'checking':
    case 'unpacking':
      return { kind: 'verifying', bundleId: download.bundleId, source: download.source, stage: download.state };
    case 'failed':
      return { kind: 'failed', bundleId: download.bundleId, source: download.source, step: download.step, error: transferError(download.error.name, download.source) };
    case 'noSpace':
      return { kind: 'failed', bundleId: download.bundleId, source: download.source, step: 'download', error: 'StorageFull' };
    case 'alreadyInstalled':
      return { kind: 'alreadyInstalled', bundleId: download.bundleId };
  }
};

const TROUBLE_REASONS: readonly VoiceTroubleReason[] = ['memory', 'voiceFiles', 'program', 'unknown'];

/** A shell before desktop 0.4 gives no reason, only what memory was missing. */
const troubleReason = (reason: string | undefined, memory: MemoryShortage | null): VoiceTroubleReason => TROUBLE_REASONS.find((known) => known === reason) ?? (memory === null ? 'unknown' : 'memory');

export const toModelStatus = (dto: ModelStatusDto): ModelStatus => ({
  bundles: dto.bundles.map((bundle) => ({
    id: bundle.id,
    variant: bundle.variant,
    displayName: bundle.name,
    modelName: bundle.modelName,
    buildName: bundle.buildName,
    archiveName: bundle.archiveName,
    folderName: bundle.folderName,
    voiceCount: bundle.voiceCount,
    downloadBytes: bundle.downloadBytes,
    installedBytes: bundle.installedBytes,
    installed: bundle.installed,
    active: bundle.active,
    usedByExports: bundle.usedByExports,
  })),
  engine: dto.engine.state,
  engineTrouble: dto.engine.state === 'failed' ? { reason: troubleReason(dto.engine.reason, dto.engine.memory), memory: dto.engine.memory } : null,
  engineBundleId: dto.engine.state === 'missing' ? null : dto.engine.bundleId,
  failedSwitch: dto.failedSwitch,
  transfer: toTransfer(dto.download),
  // A refused install says how much is free even when the overall number is unknown.
  freeBytes: dto.freeBytes ?? (dto.download.state === 'noSpace' ? dto.download.freeBytes : null),
  setupDismissed: dto.setupDismissed,
});

/** Windows ships its own ffmpeg, so there a missing or broken one means a damaged install. */
export const toExportAvailability = (dto: ExportAvailabilityDto, os: DesktopOs): ExportAvailability => {
  if (dto.available || dto.problem === null) return { available: true };
  if (os === 'windows' && dto.problem !== 'missingComponents') return { available: false, reason: 'bundledFfmpegMissing' };
  return { available: false, reason: dto.problem === 'missingComponents' ? 'ffmpegCannotMakeM4b' : 'ffmpegMissing' };
};

/** A command's rejection (`{ error: { name, code, message } }`, or a string from Tauri itself) as a `DesktopError`; an unknown name keeps its code and message. */
export const toDesktopError = (cause: unknown): DesktopError => {
  const body = readErrorBody(cause);
  if (body) return new DesktopError(isRegistryErrorName(body.name) ? body.name : INTERNAL_ERROR.name, body.code, body.message);
  console.error('Desktop command failed', cause);
  return new DesktopError(INTERNAL_ERROR.name, INTERNAL_ERROR.code, INTERNAL_ERROR.message);
};
