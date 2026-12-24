import type { AppError } from '../api/errors';
import { repairText } from './damagedBookText.ts';

export const NOTE_NOT_SAVED = 'The note was not saved.';

/** `what`: "The bookmark was not saved." An error of the registry says only why. */
export const notSavedText = (what: string, error: AppError): string => {
  switch (error.name) {
    case 'StorageFull':
      return `${what} There isn't enough free space. Free some space, then try again.`;
    case 'StorageFailed':
      return `${what} Try again.`;
    case 'TooManyBookmarks':
      return `${what} ${error.message} Delete one to add another.`;
    case 'DocumentDamaged':
      return `${what} The book’s saved data is damaged. ${repairText(1)}`;
    default:
      return `${what} ${error.message}`;
  }
};

/** Lectrice saves the place by itself and goes on trying. null: not for the reader, and the next place will tell. */
export const placeNotSavedText = (error: AppError): string | null => {
  switch (error.name) {
    case 'StorageFull':
      return "Your place is not being saved. There isn't enough free space. Free some space, and Lectrice saves it again.";
    case 'StorageFailed':
      return 'Your place is not being saved. Lectrice could not write to the disk. It keeps trying.';
    default:
      return null;
  }
};
