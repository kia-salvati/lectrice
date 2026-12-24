import type { ModelStatus } from '../../commands/types';
import { isTransferBusy } from '../../utils/modelSetup';

export const DOWNLOADING_HEADING = 'Downloading the voice';
/** The accessible name of the download's progress bar. */
export const BAR_LABEL = 'Voice download';

const DOWNLOAD_BUSY_TITLE = 'Wait for the download to finish, or cancel it.';

/** The import menu's tooltip while it waits: a running download is explained; an import being checked shows its progress right there. */
export const importBusyTitle = (status: ModelStatus): string | undefined => {
  const { transfer } = status;
  const checkingImport = transfer.kind === 'verifying' && transfer.source === 'import';
  return isTransferBusy(status) && !checkingImport ? DOWNLOAD_BUSY_TITLE : undefined;
};
