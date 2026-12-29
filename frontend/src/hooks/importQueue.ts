import { toAppError } from '../api/errors.ts';
import type { AppError } from '../api/errors.ts';
import type { DocumentId } from '../types/document';

export interface ImportedBook {
  documentId: DocumentId;
  /** It was in the library before. */
  wasThere: boolean;
}

/** One PDF to add, wherever it comes from. */
export interface ImportSource {
  name: string;
  /** Checks it, adds it and answers with its book. Aborting leaves nothing behind. */
  load: (signal: AbortSignal) => Promise<ImportedBook>;
  /** Called instead of `load` when its turn never comes: left out or cancelled before. */
  letGo?: () => void;
}

export interface ImportFailure { fileName: string; error: AppError; }

export type ImportState =
  | { phase: 'idle' }
  /** `number` is 1-based. `leftOut` counts the files over the limit of one go. */
  | { phase: 'importing'; fileName: string; number: number; total: number; leftOut: number }
  /** Read, and its book is about to take the place of the library. */
  | { phase: 'opening'; fileName: string }
  /** All through, with something to tell. */
  | { phase: 'ended'; total: number; failures: readonly ImportFailure[]; leftOut: number };

export const IDLE: ImportState = { phase: 'idle' };

export interface ImportQueueEvents {
  onState: (state: ImportState) => void;
  /** A book came in, or (null) a cancelled one may have been saved in the last moment. */
  onLibraryChanged: (added: DocumentId | null) => void;
  /** This one book came in alone, or (`atOnce`) it is wanted on the screen whatever else is added. Answers whether it is opened now. */
  openBook: (documentId: DocumentId, opens: Opening | null) => boolean;
  /** Books came in, and none of them was opened. */
  onAdded: (books: readonly AddedBook[]) => void;
}

export interface AddedBook extends ImportedBook { fileName: string; }

export type Opening = 'atOnce' | 'whenQuiet';

export interface AddOptions {
  /** Belongs to the run that these files start: every one of them was cancelled. */
  onNothingAdded?: () => void;
  /** Files that were given to Lectrice but didn't get as far as here. */
  leftOutBefore?: number;
  /**
   * For a single file. `atOnce`: its book is shown on whatever screen as soon as it is in, also while a book is read and others are added
   * before or after it; of several such wishes the last one counts. `whenQuiet`: it opens on whatever screen if nothing else is added and no
   * book is read. Without it only the library opens one that is alone.
   */
  opens?: Opening;
}

export interface ImportQueue {
  /** Who hears about the queue from now on. */
  listen: (listener: ImportQueueEvents) => void;
  /** Joins the end of a running queue. */
  add: (sources: readonly ImportSource[], options?: AddOptions) => void;
  /** Lets go of the running file and goes on with the next. */
  skip: () => void;
  /** Lets go of the running file and all that wait. Books that are in stay in. */
  cancelAll: () => void;
  /** Takes the last run's report away; a running queue is left alone. */
  clearReport: () => void;
}

interface Run {
  waiting: ImportSource[];
  fileName: string;
  number: number;
  total: number;
  leftOut: number;
  controller: AbortController;
  books: AddedBook[];
  failures: ImportFailure[];
  onNothingAdded?: () => void;
  /** For the one book of the run. */
  opens: Opening | null;
  /** The file whose book is shown as soon as it is in, and that book once it was. */
  wanted: ImportSource | null;
  shown: DocumentId | null;
}

/** Adds PDFs one after the other. Not React: `useImportQueue` owns one for the whole session. */
export const createImportQueue = (maxFilesAtOnce: number): ImportQueue => {
  let events: ImportQueueEvents | null = null;
  let running: Run | null = null;
  /** Ends when the last file is let go of, a cancelled one too, so there is never more than one in work. */
  let lane: Promise<void> = Promise.resolve();

  const publish = ({ fileName, number, total, leftOut }: Run) => events?.onState({ phase: 'importing', fileName, number, total, leftOut });

  const end = (run: Run) => {
    running = null;
    const { books, failures, total, leftOut } = run;
    const isOneBook = books.length === total && leftOut === 0 && new Set(books.map(({ documentId }) => documentId)).size === 1;
    if (isOneBook && (run.shown !== null || events?.openBook(books[0].documentId, run.opens))) {
      events?.onState({ phase: 'opening', fileName: run.fileName });
      return;
    }
    events?.onState(failures.length > 0 || leftOut > 0 ? { phase: 'ended', total, failures, leftOut } : IDLE);
    if (books.length === 0 && failures.length === 0) run.onNothingAdded?.();
    else if (books.some(({ documentId }) => documentId !== run.shown)) events?.onAdded(books);
  };

  const load = async (run: Run, source: ImportSource, signal: AbortSignal) => {
    if (signal.aborted) {
      source.letGo?.();
      return;
    }
    try {
      const book = await source.load(signal);
      if (!signal.aborted) run.books.push({ ...book, fileName: source.name });
      events?.onLibraryChanged(signal.aborted ? null : book.documentId);
      if (!signal.aborted && source === run.wanted && events?.openBook(book.documentId, 'atOnce')) run.shown = book.documentId;
    } catch (cause) {
      if (signal.aborted) {
        events?.onLibraryChanged(null);
      } else {
        console.error('Import failed', cause);
        run.failures.push({ fileName: source.name, error: toAppError(cause) });
      }
    }
    // A skipped file's place in the queue was given on when it was skipped.
    if (!signal.aborted) next(run);
  };

  const next = (run: Run) => {
    const source = run.waiting.shift();
    if (source === undefined) {
      end(run);
      return;
    }
    const controller = new AbortController();
    run.controller = controller;
    run.fileName = source.name;
    run.number += 1;
    publish(run);
    lane = lane.then(() => load(run, source, controller.signal));
  };

  const add = (sources: readonly ImportSource[], { onNothingAdded, leftOutBefore = 0, opens }: AddOptions = {}) => {
    const taken = sources.slice(0, maxFilesAtOnce);
    const tooMany = sources.slice(maxFilesAtOnce);
    tooMany.forEach((source) => source.letGo?.());
    const leftOut = leftOutBefore + tooMany.length;
    if (taken.length === 0 && leftOut === 0) return;
    const wanted = opens === 'atOnce' && taken.length === 1 && leftOut === 0 ? taken[0] : null;
    if (running !== null) {
      running.waiting.push(...taken);
      running.total += taken.length;
      running.leftOut += leftOut;
      running.wanted = wanted ?? running.wanted;
      publish(running);
      return;
    }
    if (taken.length === 0) {
      events?.onState({ phase: 'ended', total: 0, failures: [], leftOut });
      return;
    }
    running = { waiting: taken, fileName: '', number: 0, total: taken.length, leftOut, controller: new AbortController(), books: [], failures: [], onNothingAdded, opens: opens ?? null, wanted, shown: null };
    next(running);
  };

  const skip = () => {
    if (running === null) return;
    running.controller.abort();
    next(running);
  };

  const cancelAll = () => {
    if (running === null) return;
    running.controller.abort();
    running.waiting.forEach((source) => source.letGo?.());
    end({ ...running, leftOut: 0 });
  };

  const clearReport = () => {
    if (running === null) events?.onState(IDLE);
  };

  const listen = (listener: ImportQueueEvents) => {
    events = listener;
  };

  return { listen, add, skip, cancelAll, clearReport };
};
