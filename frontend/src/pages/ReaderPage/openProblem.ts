import type { AppError } from '../../api/errors';
import { repairText } from '../../utils/damagedBookText.ts';

/** Why a book can't be opened, and what to do. */
export interface OpenProblem {
  title: string;
  text: string;
  /** Another try can help. */
  canRetry: boolean;
}

const REPAIR = repairText(1);

export const openProblem = (error: AppError | null): OpenProblem => {
  switch (error?.name) {
    case 'DocumentDamaged':
      return { title: 'This book’s saved data is damaged', text: `Lectrice can’t read what it saved of this book. ${REPAIR}`, canRetry: false };
    // A core that doesn't know `DocumentDamaged` says this for damaged data as well as for a disk that doesn't answer.
    case 'StorageFailed':
      return { title: 'This book’s saved data can’t be read', text: `Try again first. If that doesn’t help, the data is damaged. ${REPAIR}`, canRetry: true };
    case 'DocumentNotFound':
      return { title: 'Document not found', text: 'It may have been removed from the library, or its saved copy is damaged. Open its PDF again to bring it back.', canRetry: false };
    default:
      return { title: 'This book could not be opened', text: error?.message ?? 'Something went wrong.', canRetry: true };
  }
};
