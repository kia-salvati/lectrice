import { api } from '../api';
import { ApiError, ClientError } from '../api/errors';
import type { ImportSource } from '../hooks/importQueue';
import { importedBook } from '../hooks/pdfFileSource';
import type { ClientErrorName } from '../types/errors';
import { newRequestId } from '../utils/requestId';
import { DesktopError } from './commands/errors';
import type { DesktopCommands, OpenedFile } from './commands/types';

/** The shell reads the file itself, so it answers what the page finds out about a dropped one. */
const SAME_AS_DROPPED: Partial<Record<DesktopError['name'], ClientErrorName>> = { FileUnreadable: 'FileGone', UploadMissingFile: 'FileEmpty', UploadTooLarge: 'FileTooLarge' };

/** The import queue tells failures in the words for uploads. */
const toImportError = (cause: unknown): unknown => {
  if (!(cause instanceof DesktopError)) return cause;
  const same = SAME_AS_DROPPED[cause.name];
  return same ? new ClientError(same, { cause }) : new ApiError(cause.name, cause.code, cause.message, 0);
};

/** Rejects as soon as `signal` aborts; a command can't be aborted itself. */
const whenAborted = (signal: AbortSignal): Promise<never> => new Promise((_, reject) => {
  const abort = () => reject(new DOMException('Aborted', 'AbortError'));
  if (signal.aborted) abort();
  else signal.addEventListener('abort', abort, { once: true });
});

/** Tells the shell which files it can forget, all of one moment together: that can be hundreds. */
const createDropper = (commands: DesktopCommands): ((token: string) => void) => {
  let tokens: string[] = [];
  return (token) => {
    tokens.push(token);
    if (tokens.length > 1) return;
    queueMicrotask(() => {
      commands.dropOpenedFiles(tokens).catch((cause: unknown) => console.error('Opened files could not be let go', cause));
      tokens = [];
    });
  };
};

/** PDFs that come through the shell: opened from the file manager, or dropped where the page can't get them itself. The shell knows their paths; the page has a token for each, good for one try. */
export const openedFileSources = (commands: DesktopCommands, files: readonly OpenedFile[]): ImportSource[] => {
  const drop = createDropper(commands);
  return files.map((file) => openedFileSource(commands, file, drop));
};

const openedFileSource = (commands: DesktopCommands, { token, name }: OpenedFile, drop: (token: string) => void): ImportSource => ({
  name,
  letGo: () => drop(token),
  load: async (signal) => {
    const requestId = newRequestId();
    const importing = commands.importOpenedFile(token, requestId);
    try {
      return importedBook(await Promise.race([importing, whenAborted(signal)]));
    } catch (cause) {
      if (!signal.aborted) throw toImportError(cause);
      importing.catch(() => {});
      // Answered once nothing is left of the import.
      await api.cancelRequest(requestId).catch((failure: unknown) => console.warn('Cancelling failed', failure));
      throw cause;
    }
  },
});
