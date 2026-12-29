import type { BackupSettings } from '../../utils/backupSettings';
import type { Theme } from '../../utils/theme';
import type { AudioExport, ImportResult } from '../../types/api';
import type { DocumentId } from '../../types/document';
import type { DesktopErrorName } from '../../types/errors';

/*
 * The desktop shell's own commands, as the UI sees them. The Tauri adapter (`./tauri.ts`) implements them over
 * `invoke` and the `model-status` event, translating the shell's wire format (`./wire.ts`, contract in
 * lectrice-desktop's `docs/2026-10-24-desktop-model-contract.md`); the tests use an in-memory fake in `tests/mocks/`.
 * Every rejection is a `DesktopError` (`./errors.ts`) carrying one of
 * the registry names.
 */

/** A bundle id from the shell's manifest. */
export type ModelBundleId = string;
/** `int8` is the retired official Smaller model: the shell lists it only while it is installed or partly downloaded. */
export type ModelVariant = 'fast' | 'fp32' | 'small' | 'int8';

/** An unfinished export made with a bundle's engine. */
export interface ExportUse { exportId: string; title: string; }

export interface ModelBundle {
  id: ModelBundleId;
  variant: ModelVariant;
  /** From the manifest: "Fast", "Full quality", "Small". */
  displayName: string;
  /** From the manifest: the model itself, e.g. "Kokoro 82M v1.0". */
  modelName: string;
  /** From the manifest: which build of that model, e.g. "original, 32-bit". */
  buildName: string;
  /** The download's file name, e.g. "….tar.bz2". */
  archiveName: string;
  /** The folder an unpacked bundle has. */
  folderName: string;
  voiceCount: number;
  downloadBytes: number;
  installedBytes: number;
  installed: boolean;
  /** The bundle the engine uses (or is loading). At most one. */
  active: boolean;
  /** Switching away asks first while this isn't empty; deleting is refused. */
  usedByExports: readonly ExportUse[];
}

export type EngineStatus = 'missing' | 'loading' | 'ready' | 'failed';

/** The voice engine wasn't loaded because this much memory wasn't free. */
export interface MemoryShortage { neededBytes: number; availableBytes: number; }

/**
 * `voiceFiles`: one is missing or damaged; `program`: the part of Lectrice that speaks is missing or of another version;
 * `unknown`: it breaks again and again, or the shell doesn't say.
 */
export type VoiceTroubleReason = 'memory' | 'voiceFiles' | 'program' | 'unknown';

/** Why there is no voice. `memory` without numbers: the system ended the voice while it spoke. */
export interface VoiceTrouble { reason: VoiceTroubleReason; memory: MemoryShortage | null; }

/** The last switch failed and the voice used before is back. */
export interface FailedSwitch { bundleId: ModelBundleId; memory: MemoryShortage | null; }

export type TransferSource = 'download' | 'import';

export type TransferErrorName = Extract<DesktopErrorName, 'ModelDownloadFailed' | 'ModelChecksumMismatch' | 'StorageFull' | 'StorageFailed' | 'FileUnreadable'>;

/**
 * The part of a download or import that failed. `request`: the server has no such file or refuses it; `connection`: the
 * connection failed on every try, and what was loaded is kept.
 */
export type TransferStep = 'request' | 'connection' | 'download' | 'check' | 'unpack' | 'install';

/** `unreachable`: no connection was made; `stalled`: it is open, but nothing comes; `cut`: it ended too early; `server`: an error that may pass. */
export type WaitReason = 'unreachable' | 'stalled' | 'cut' | 'server';

interface TransferProgress { bundleId: ModelBundleId; doneBytes: number; totalBytes: number; }

/** The one download or file import that may be under way (spec §9.2). An import's bundle is known once its hash matched, or (`failed` at `check`) when the file is an incomplete or damaged copy of it. */
export type ModelTransfer =
  | { kind: 'none' }
  | { kind: 'starting'; bundleId: ModelBundleId }
  | ({ kind: 'downloading'; bytesPerSecond: number | null } & TransferProgress)
  /** The first damaged part is downloaded again; the second failure is `failed` with ModelChecksumMismatch. */
  | ({ kind: 'retrying' } & TransferProgress)
  | ({ kind: 'paused' } & TransferProgress)
  | ({ kind: 'waitingForNetwork'; retryInSeconds: number; reason: WaitReason } & TransferProgress)
  | { kind: 'verifying'; bundleId: ModelBundleId | null; source: TransferSource; stage: 'checking' | 'unpacking' }
  | { kind: 'failed'; bundleId: ModelBundleId | null; source: TransferSource; step: TransferStep; error: TransferErrorName }
  /** An imported file or folder is a model that is installed already: nothing was changed. Dismissed with cancel. */
  | { kind: 'alreadyInstalled'; bundleId: ModelBundleId };

export interface ModelStatus {
  bundles: readonly ModelBundle[];
  engine: EngineStatus;
  /** With `engine: 'failed'`. */
  engineTrouble: VoiceTrouble | null;
  /** What the engine speaks with, or couldn't be loaded with. */
  engineBundleId: ModelBundleId | null;
  failedSwitch: FailedSwitch | null;
  transfer: ModelTransfer;
  /** Free space on the drive that holds the models; null when the system can't tell. */
  freeBytes: number | null;
  /** "Not now, just read" was chosen (kept across restarts). */
  setupDismissed: boolean;
}

/** `model_delete` refuses a bundle unfinished exports use, and names them. */
export interface ModelDeleteResult { deleted: boolean; blockingExports: readonly ExportUse[]; }

/** "Import from file…" picks a downloaded archive; a folder is an unpacked bundle. */
export type ModelImportKind = 'archive' | 'folder';

export type DesktopOs = 'linux' | 'windows';

export interface AppInfo {
  appVersion: string;
  coreVersion: string;
  os: DesktopOs;
  /** "x64" */
  arch: string;
}

export interface BookRemovalFacts {
  /** The book's folder and its cached audio. */
  freedBytes: number;
  /** An export of it is waiting, running or paused; removing the book cancels it. */
  hasUnfinishedExport: boolean;
  /** Finished audiobooks still inside Lectrice. Files saved elsewhere are never touched and not counted. */
  exportFiles: number;
  exportBytes: number;
}

export type ExportUnavailableReason = 'ffmpegMissing' | 'ffmpegCannotMakeM4b' | 'bundledFfmpegMissing';

export type ExportAvailability = { available: true } | { available: false; reason: ExportUnavailableReason };

/** The native "Save as" dialog, then the move. `cancelled` when the dialog was closed without a choice. */
export type SaveAsResult = { outcome: 'saved'; path: string } | { outcome: 'cancelled' };

/** The fixed list `open_link` accepts; never a free-form URL. */
export type LinkId = 'releases' | 'source' | 'modelDownloads' | 'thirdPartyLicenses';

export type LicenseTextId = 'lectrice' | 'kokoro' | 'sherpaOnnx' | 'espeakNg' | 'onnxruntime' | 'pdfium' | 'ffmpeg' | 'tauri' | 'react' | 'atkinsonHyperlegible' | 'openDyslexic';

/** The license texts the app ships. A text this build doesn't carry (FFmpeg on Linux) is missing. */
export interface Licenses {
  texts: Partial<Record<LicenseTextId, string>>;
  /** The Rust crates and npm packages in the bundled full list; null when the build has no list. */
  otherPackages: number | null;
}

/*
 * "Let my phone use this computer" (lectrice-desktop `docs/2026-11-13-phone-helper-spec.md`, UX brief
 * `docs/2026-11-13-phone-helper-ux-brief.md` §3). The shell sends these shapes as they are (event `phone-helper`).
 */

export type PhoneHelperListening = 'off' | 'starting' | 'ready' | 'failed';

/** Why a phone may not reach this computer; null when nothing is known to be wrong. */
export type PhoneHelperNotice =
  | { kind: 'windowsFirstListen' }
  | { kind: 'linuxFirewall'; commands: readonly string[] }
  | { kind: 'noNetwork' }
  | { kind: 'portInUse'; port: number };

/** The helper listens only on networks the user allowed. */
export type PhoneHelperNetwork = { kind: 'allowed'; name: string | null } | { kind: 'other'; name: string | null } | { kind: 'none' };

export interface PairedPhone {
  /** 16 hex digits, stable. */
  peerId: string;
  name: string;
  state: 'making' | 'connected' | 'offline';
  /** ISO time of the last session; null if it never connected since pairing. */
  lastSeenAt: string | null;
}

/** A wrong code never brings a new code by itself. */
export type PhonePairing =
  | { kind: 'none' }
  | { kind: 'showing'; code: string; expiresAt: number; totalSeconds: number; wrongCodes: number; trying: readonly string[] }
  | { kind: 'paired'; phoneName: string; peerId: string }
  | { kind: 'expired' }
  | { kind: 'tooManyWrongCodes'; lastFrom: string | null }
  | { kind: 'coolingDown'; until: number };

export interface PhoneModelRequest { bundleId: ModelBundleId; displayName: string; modelName: string; downloadBytes: number; phoneName: string; }

export interface PhoneHelperStatus {
  enabled: boolean;
  listening: PhoneHelperListening;
  computerName: string;
  /** "192.168.1.20:47878"; the first is the one to show. Empty while off. */
  addresses: readonly string[];
  notice: PhoneHelperNotice | null;
  network: PhoneHelperNetwork;
  phones: readonly PairedPhone[];
  pairing: PhonePairing;
  /** A phone asked for a voice this computer doesn't have. */
  modelRequest: PhoneModelRequest | null;
  versionMismatch: { update: 'computer' | 'phone'; phoneName: string } | null;
  downloadVoicesForPhone: boolean;
  port: number;
}

/**
 * An export and the computer's own sleep: held off while it runs on mains power, let go on battery. `unavailable`: this
 * system has no way to hold it.
 */
export type ExportAwake = 'notNeeded' | 'awake' | 'onBattery' | 'unavailable';

/** A PDF opened with Lectrice from the file manager, or dropped where the page can't get it itself. The page never learns its path. */
export interface OpenedFile { token: string; name: string; sizeBytes: number; }
/** `leftOut`: how many more there were than the shell keeps waiting. */
export interface OpenedFiles { files: OpenedFile[]; leftOut: number; }

/** What went into a new backup file. */
export interface SavedBackup {
  savedAt: string;
  books: number;
  /** Books in the library that are not in the file: they can't be read, or it had no room for them. */
  booksLeftOut: number;
  /** The same for books that wait for their PDF. */
  waitingLeftOut: number;
}

/** What a backup file holds, before anything is restored. */
export interface BackupSummary {
  createdAt: string;
  device: 'desktop' | 'android' | 'other';
  booksHere: number;
  /** They would wait for their PDF. */
  booksMissing: number;
  /** They aren't here, and the file has no place, bookmark or name for them. */
  booksWithNothing: number;
  /** Entries of the file that can't be believed. */
  booksSkipped: number;
  hasSettings: boolean;
}

/** What a restore came to. */
export interface RestoreReport {
  booksUpdated: number;
  /** They had everything the backup knows. */
  booksUnchanged: number;
  /** They get their place, bookmarks and name when their PDF is added. */
  booksWaiting: number;
  /** They would wait, too, but there is only room for so many. */
  booksLeftOut: number;
  /** They aren't here, and the file has nothing for them. */
  booksWithNothing: number;
  booksSkipped: number;
  /** They couldn't be read or written and are as they were. */
  booksFailed: number;
  /** No room in the book, or none among the books that wait. */
  bookmarksLeftOut: number;
  /** No room for them among the books that wait. Their bookmarks are kept. */
  notesLeftOut: number;
  /** Notes that were here and gave way to a different one in the backup, which was changed later. */
  notesReplaced: number;
  /** Notes in the backup that gave way to a different one here. */
  notesNotUsed: number;
  openBookKeptPlace: boolean;
  /** Null when they weren't asked for. */
  settings: BackupSettings | null;
}

export interface DesktopCommands {
  appInfo(): Promise<AppInfo>;
  licenses(): Promise<Licenses>;
  modelStatus(): Promise<ModelStatus>;
  /** Status changes (the `model-status` event, at most 4 per second). Returns the unsubscribe. */
  onModelStatus(listener: (status: ModelStatus) => void): () => void;
  /** Starts, resumes or retries the download of one bundle. */
  modelDownloadStart(bundleId: ModelBundleId): Promise<void>;
  modelDownloadPause(): Promise<void>;
  /** Also deletes the partial download. After a failed download or import it only clears the failure. */
  modelDownloadCancel(): Promise<void>;
  /**
   * Opens the native file (or folder) dialog on the Rust side; progress and failures come through `onModelStatus`.
   * False when the dialog was cancelled.
   */
  modelImport(kind: ModelImportKind): Promise<boolean>;
  /** Makes the bundle the engine's (engine reloads); also the retry after `engine: 'failed'`. */
  modelActivate(bundleId: ModelBundleId): Promise<void>;
  /** Not deleted while an unfinished export needs this bundle. */
  modelDelete(bundleId: ModelBundleId): Promise<ModelDeleteResult>;
  /** "Not now, just read". */
  modelSetupDismiss(): Promise<void>;
  /** The files opened from outside that nobody took yet, each handed out once. */
  takeOpenedFiles(): Promise<OpenedFiles>;
  /** The files of the last drop on the window, once, where the web view keeps them from the page. */
  takeDroppedFiles(): Promise<OpenedFiles>;
  /** Files that were taken but won't be imported: the shell lets go of them. */
  dropOpenedFiles(tokens: string[]): Promise<void>;
  /** More files are waiting (the `opened-files` event). Returns the unsubscribe. */
  onOpenedFiles(listener: () => void): () => void;
  /** Adds an opened file; a token works once. Cancelled by `api.cancelRequest(requestId)`. */
  importOpenedFile(token: string, requestId: string): Promise<ImportResult>;
  /** What the question before a removal says. */
  bookRemovalFacts(documentId: DocumentId): Promise<BookRemovalFacts>;
  /** Hides the book and pauses its unfinished export. Several can wait together for `bookPurge`. */
  bookRemove(documentId: DocumentId, deleteExports: boolean): Promise<void>;
  /** "Undo": the book is back as it was. Rejects with `DocumentNotFound` once it was deleted. */
  bookRestore(documentId: DocumentId): Promise<void>;
  /** The undo time is over: every removed book is deleted. Quitting does the same. */
  bookPurge(): Promise<void>;
  /** Every book's exports, newest first (the "ready" toast). */
  exportList(): Promise<AudioExport[]>;
  /** Moves the finished file where the user picks; rejects with `StorageFull` or `StorageFailed`. */
  exportSaveAs(exportId: string): Promise<SaveAsResult>;
  /** Rejects with `ExportNotFound` when the file was moved or deleted outside Lectrice. */
  exportReveal(exportId: string): Promise<void>;
  /** The ffmpeg check (spec §8.1); while it fails, every call looks again ("Check again"). */
  exportAvailability(): Promise<ExportAvailability>;
  exportAwake(): Promise<ExportAwake>;
  /** The `export-awake` event. Returns the unsubscribe. */
  onExportAwake(listener: (awake: ExportAwake) => void): () => void;
  /** `playing`: the reader wants to hear the book, also while its audio is prepared. Repeated while it plays. */
  listeningState(state: { playing: boolean; stayAwake: boolean }): Promise<void>;
  /** Opens the save dialog. Null when it was closed. */
  backupSave(settings: BackupSettings): Promise<SavedBackup | null>;
  /** Opens the file dialog and reads the file. Null when it was closed. Rejects with `BackupInvalid`, `BackupTooNew` or `FileUnreadable`. */
  backupOpen(): Promise<{ token: string; summary: BackupSummary } | null>;
  /** The places of `openBooks` stay as they are: the book that is heard and the one on the screen. After a failure the token is still good. */
  backupRestore(request: { token: string; withSettings: boolean; openBooks: readonly DocumentId[] }): Promise<RestoreReport>;
  /** The question was cancelled. */
  backupDiscard(token: string): Promise<void>;
  /** How many books of restored backups wait for their PDF. */
  backupWaiting(): Promise<number>;
  /** Deletes their places, bookmarks and names for good, and says how many books that were. */
  backupForgetWaiting(): Promise<number>;
  openLink(linkId: LinkId): Promise<void>;
  /** The card of a note is open: before the window closes, the shell asks whether everything typed is saved. */
  noteOpen(open: boolean): Promise<void>;
  /** That question (the `window-closing` event); the window waits a moment for `windowCloseAnswer`. Returns the unsubscribe. */
  onWindowClosing(listener: () => void): () => void;
  /** Everything typed is saved, or (false) the window should stay open. */
  windowCloseAnswer(mayClose: boolean): Promise<void>;
  /** The theme picked in the page: the window's background and title bar follow it, also at the next start. */
  windowTheme(theme: Theme): Promise<void>;
  phoneHelperStatus(): Promise<PhoneHelperStatus>;
  /** Status changes (the `phone-helper` event, at most 2 per second). Returns the unsubscribe. */
  onPhoneHelperStatus(listener: (status: PhoneHelperStatus) => void): () => void;
  phoneHelperSetEnabled(enabled: boolean): Promise<void>;
  /** "Pair a phone", also "New code". */
  phoneHelperPairStart(): Promise<void>;
  phoneHelperPairCancel(): Promise<void>;
  phoneHelperForget(peerId: string): Promise<void>;
  /** This computer's name: 1–40 characters, trimmed. */
  phoneHelperRename(name: string): Promise<void>;
  phoneHelperSetDownloadVoices(on: boolean): Promise<void>;
  /** 1024–65535. */
  phoneHelperSetPort(port: number): Promise<void>;
  phoneHelperDismissModelRequest(): Promise<void>;
  phoneHelperDismissVersionMismatch(): Promise<void>;
  /** "Use on this network too". */
  phoneHelperAllowThisNetwork(): Promise<void>;
}
