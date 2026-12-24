import { toAppError } from '../api/errors.ts';
import type { AppError } from '../api/errors.ts';
import type { DocumentId } from '../types/document';

/** One PDF to add, wherever it comes from. */
export interface ImportSource {
  name: string;
  /** Checks it, adds it and answers with its book. Aborting leaves nothing behind. */
  load: (signal: AbortSignal) => Promise<DocumentId>;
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
  /** Every file of the run was this one book, and none was left out. Answers whether it is opened now. */
  openBook: (documentId: DocumentId) => boolean;
  onEnded: (counts: { added: number; total: number }) => void;
}

export interface ImportQueue {
  /** Who hears about the queue from now on. */
  listen: (listener: ImportQueueEvents) => void;
  /**
   * Joins the end of a running queue. `onNothingAdded` belongs to the run it starts: every file was cancelled.
   * `leftOutBefore` counts files that were given to Lectrice but didn't get as far as here.
   */
  add: (sources: readonly ImportSource[], onNothingAdded?: () => void, leftOutBefore?: number) => void;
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
  books: DocumentId[];
  failures: ImportFailure[];
  onNothingAdded?: () => void;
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
    const isOneBook = books.length === total && leftOut === 0 && new Set(books).size === 1;
    if (isOneBook && events?.openBook(books[0])) {
      events.onState({ phase: 'opening', fileName: run.fileName });
      return;
    }
    events?.onState(failures.length > 0 || leftOut > 0 ? { phase: 'ended', total, failures, leftOut } : IDLE);
    if (books.length === 0 && failures.length === 0) run.onNothingAdded?.();
    else events?.onEnded({ added: books.length, total });
  };

  const load = async (run: Run, source: ImportSource, signal: AbortSignal) => {
    if (signal.aborted) {
      source.letGo?.();
      return;
    }
    try {
      const documentId = await source.load(signal);
      if (!signal.aborted) run.books.push(documentId);
      events?.onLibraryChanged(signal.aborted ? null : documentId);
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

  const add = (sources: readonly ImportSource[], onNothingAdded?: () => void, leftOutBefore = 0) => {
    const taken = sources.slice(0, maxFilesAtOnce);
    const tooMany = sources.slice(maxFilesAtOnce);
    tooMany.forEach((source) => source.letGo?.());
    const leftOut = leftOutBefore + tooMany.length;
    if (taken.length === 0 && leftOut === 0) return;
    if (running !== null) {
      running.waiting.push(...taken);
      running.total += taken.length;
      running.leftOut += leftOut;
      publish(running);
      return;
    }
    if (taken.length === 0) {
      events?.onState({ phase: 'ended', total: 0, failures: [], leftOut });
      return;
    }
    running = { waiting: taken, fileName: '', number: 0, total: taken.length, leftOut, controller: new AbortController(), books: [], failures: [], onNothingAdded };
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
