import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { AudioExport, ImportResult } from '../../types/api';
import type { AppInfo, BackupSummary, BookRemovalFacts, DesktopCommands, DesktopOs, ExportAwake, Licenses, ModelDeleteResult, ModelStatus, OpenedFiles, PhoneHelperStatus, RestoreReport, SaveAsResult, SavedBackup } from './types';
import { toDesktopError, toExportAvailability, toModelStatus } from './wire';
import type { ExportAvailabilityDto, ModelStatusDto } from './wire';

const MODEL_STATUS_EVENT = 'model-status';
const PHONE_HELPER_EVENT = 'phone-helper';
const EXPORT_AWAKE_EVENT = 'export-awake';
const OPENED_FILES_EVENT = 'opened-files';
const WINDOW_CLOSING_EVENT = 'window-closing';

interface AppInfoDto { version: string; coreVersion: string; os: DesktopOs; arch: string; }

/** `invoke`, with every rejection turned into a `DesktopError`. */
const call = async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
  try {
    return await invoke<T>(command, args);
  } catch (cause) {
    throw toDesktopError(cause);
  }
};

/**
 * The desktop shell's commands over Tauri's IPC (desktop spec §4.4). The model status reaches the listeners only from
 * the `model-status` event, which the shell sends on every change in order; the statuses the commands answer with
 * could arrive out of order with it, so they are dropped. One event listener, registered when the page loads.
 */
export const createTauriDesktopCommands = (): DesktopCommands => {
  const listeners = new Set<(status: ModelStatus) => void>();
  listen<ModelStatusDto>(MODEL_STATUS_EVENT, (event) => {
    const status = toModelStatus(event.payload);
    listeners.forEach((listener) => listener(status));
  }).catch((cause: unknown) => console.error('Cannot listen for the model status', cause));

  // The shell sends the phone helper status in the UI's own shape (lectrice-desktop `commands/phone_helper.rs`).
  const phoneListeners = new Set<(status: PhoneHelperStatus) => void>();
  listen<PhoneHelperStatus>(PHONE_HELPER_EVENT, (event) => {
    phoneListeners.forEach((listener) => listener(event.payload));
  }).catch((cause: unknown) => console.error('Cannot listen for the phone helper status', cause));

  const awakeListeners = new Set<(awake: ExportAwake) => void>();
  listen<ExportAwake>(EXPORT_AWAKE_EVENT, (event) => {
    awakeListeners.forEach((listener) => listener(event.payload));
  }).catch((cause: unknown) => console.error('Cannot listen for the export awake state', cause));

  const openedFilesListeners = new Set<() => void>();
  const hearsOpenedFiles = listen(OPENED_FILES_EVENT, () => openedFilesListeners.forEach((listener) => listener())).catch((cause: unknown) => console.error('Cannot listen for opened files', cause));

  const closingListeners = new Set<() => void>();
  listen(WINDOW_CLOSING_EVENT, () => closingListeners.forEach((listener) => listener())).catch((cause: unknown) => console.error('Cannot listen for the closing window', cause));

  const statusCommand = async (command: string, args?: Record<string, unknown>): Promise<void> => {
    await call<unknown>(command, args);
  };

  let info: Promise<AppInfo> | null = null;
  const appInfo = (): Promise<AppInfo> => {
    info ??= call<AppInfoDto>('app_info').then(({ version, ...rest }) => ({ appVersion: version, ...rest }));
    return info;
  };

  return {
    appInfo,
    licenses: () => call<Licenses>('licenses'),

    modelStatus: async () => toModelStatus(await call<ModelStatusDto>('model_status')),

    onModelStatus(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },

    modelDownloadStart: (bundleId) => statusCommand('model_download_start', { bundleId }),
    modelDownloadPause: () => statusCommand('model_download_pause'),
    modelDownloadCancel: () => statusCommand('model_download_cancel'),
    modelImport: async (kind) => (await call<ModelStatusDto | null>('model_import', { kind })) !== null,
    modelActivate: (bundleId) => statusCommand('model_activate', { bundleId }),
    async modelDelete(bundleId) {
      const { deleted, blockingExports } = await call<ModelDeleteResult>('model_delete', { bundleId });
      return { deleted, blockingExports };
    },
    modelSetupDismiss: () => statusCommand('model_setup_dismiss'),

    async takeOpenedFiles() {
      // Listening first: files that come between the answer and the first event would wait unseen.
      await hearsOpenedFiles;
      return call<OpenedFiles>('take_opened_files');
    },
    takeDroppedFiles: () => call<OpenedFiles>('take_dropped_files'),
    dropOpenedFiles: (tokens) => call<void>('drop_opened_files', { tokens }),
    onOpenedFiles(listener) {
      openedFilesListeners.add(listener);
      return () => openedFilesListeners.delete(listener);
    },
    importOpenedFile: (token, requestId) => call<ImportResult>('import_opened_file', { token, requestId }),

    bookRemovalFacts: (documentId) => call<BookRemovalFacts>('book_removal_facts', { documentId }),
    bookRemove: (documentId, deleteExports) => call<void>('book_remove', { documentId, deleteExports }),
    bookRestore: (documentId) => call<void>('book_restore', { documentId }),
    bookPurge: () => call<void>('book_purge'),

    exportList: () => call<AudioExport[]>('export_list'),
    exportSaveAs: (exportId) => call<SaveAsResult>('export_save_as', { exportId }),
    exportReveal: (exportId) => call<void>('export_reveal', { exportId }),
    async exportAvailability() {
      const [dto, { os }] = await Promise.all([call<ExportAvailabilityDto>('export_availability'), appInfo()]);
      return toExportAvailability(dto, os);
    },

    exportAwake: () => call<ExportAwake>('export_awake'),
    onExportAwake(listener) {
      awakeListeners.add(listener);
      return () => awakeListeners.delete(listener);
    },

    listeningState: ({ playing, stayAwake }) => call<void>('listening_state', { playing, stayAwake }),
    backupSave: (settings) => call<SavedBackup | null>('backup_save', { settings }),
    backupOpen: () => call<{ token: string; summary: BackupSummary } | null>('backup_open'),
    // A shell before desktop 0.4 takes one book, `openBook`, and passes over the rest.
    backupRestore: ({ token, withSettings, openBooks }) => call<RestoreReport>('backup_restore', { token, withSettings, openBooks, openBook: openBooks[0] ?? null }),
    backupDiscard: (token) => call<void>('backup_discard', { token }),
    backupWaiting: () => call<number>('backup_waiting'),
    backupForgetWaiting: () => call<number>('backup_forget_waiting'),

    windowTheme: (theme) => call<void>('window_theme', { theme }),
    noteOpen: (open) => call<void>('note_open', { open }),
    onWindowClosing(listener) {
      closingListeners.add(listener);
      return () => closingListeners.delete(listener);
    },
    windowCloseAnswer: (mayClose) => call<void>('window_close_answer', { mayClose }),
    openLink: (linkId) => call<void>('open_link', { linkId }),

    phoneHelperStatus: () => call<PhoneHelperStatus>('phone_helper_status'),
    onPhoneHelperStatus(listener) {
      phoneListeners.add(listener);
      return () => phoneListeners.delete(listener);
    },
    phoneHelperSetEnabled: (enabled) => call<void>('phone_helper_set_enabled', { enabled }),
    phoneHelperPairStart: () => call<void>('phone_helper_pair_start'),
    phoneHelperPairCancel: () => call<void>('phone_helper_pair_cancel'),
    phoneHelperForget: (peerId) => call<void>('phone_helper_forget', { peerId }),
    phoneHelperRename: (name) => call<void>('phone_helper_rename', { name }),
    phoneHelperSetDownloadVoices: (on) => call<void>('phone_helper_set_download_voices', { on }),
    phoneHelperSetPort: (port) => call<void>('phone_helper_set_port', { port }),
    phoneHelperDismissModelRequest: () => call<void>('phone_helper_dismiss_model_request'),
    phoneHelperDismissVersionMismatch: () => call<void>('phone_helper_dismiss_version_mismatch'),
    phoneHelperAllowThisNetwork: () => call<void>('phone_helper_allow_this_network'),
  };
};
