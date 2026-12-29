import type { DesktopErrorName } from '../../types/errors.ts';
import { formatCount } from '../../utils/numbers.ts';
import { DesktopError } from '../commands/errors.ts';
import type { BackupSummary, RestoreReport, SavedBackup } from '../commands/types.ts';

export type BackupAction = 'save' | 'open' | 'restore' | 'forgetWaiting';

interface ProblemTexts { byName: Partial<Record<DesktopErrorName, string>>; other: string; }

/** What happened and what to do, for each thing that can be tried. */
const PROBLEMS: Record<BackupAction, ProblemTexts> = {
  save: {
    byName: { StorageFull: "The backup was not saved: there isn't enough free space. Free some space or choose another drive, then save it again." },
    other: 'The backup was not saved. Try again, in another folder.',
  },
  open: {
    byName: {
      BackupInvalid: "This isn't a Lectrice backup, or it is damaged. Choose a file that Lectrice saved as a backup.",
      BackupTooNew: 'This backup was made by a newer Lectrice. Update this app, then restore it.',
      FileUnreadable: 'This file could not be read. It may have been moved, or belong to someone else. Choose it again, or choose another one.',
    },
    other: 'The backup could not be opened. Try again.',
  },
  restore: {
    byName: {
      StorageFull: "Not everything could be restored: there isn't enough free space. Free some space, then press Restore again.",
      FileUnreadable: 'Nothing was restored: the backup is no longer open. Choose the file again.',
    },
    other: 'Not everything could be restored. Press Restore again. What came back already stays.',
  },
  forgetWaiting: {
    byName: {},
    other: 'The books that wait for their PDF were not forgotten. Press Forget again.',
  },
};

export const backupProblem = (action: BackupAction, cause: unknown): string => {
  const { byName, other } = PROBLEMS[action];
  return (cause instanceof DesktopError ? byName[cause.name] : undefined) ?? other;
};

const books = (count: number): string => `${formatCount(count)} ${count === 1 ? 'book' : 'books'}`;

/** "23 December 2026" */
export const formatDay = (isoDate: string): string => new Date(isoDate).toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' });

const DEVICE: Record<BackupSummary['device'], string> = { desktop: ' on a computer', android: ' on a phone', other: '' };

/** "Made on 23 December 2026 on a phone." */
export const madeText = ({ createdAt, device }: BackupSummary): string => `Made on ${formatDay(createdAt)}${DEVICE[device]}.`;

const damaged = (count: number): string => (count === 1 ? "1 book in the file can't be read and is left out" : `${books(count)} in the file can't be read and are left out`);

/** Books that aren't here and for which the file has nothing. */
const withNothing = (count: number, verb: string): string[] => (count > 0 ? [`${books(count)} ${verb} no place, bookmark or name to bring back`] : []);

/** What a restore would do, before it is done. */
export const summaryLines = ({ booksHere, booksMissing, booksWithNothing, booksSkipped }: BackupSummary): string[] => [
  ...(booksHere > 0 ? [`${books(booksHere)} ${booksHere === 1 ? 'is' : 'are'} here: place and bookmarks come back`] : []),
  ...(booksMissing > 0 ? [`${books(booksMissing)} ${booksMissing === 1 ? 'is missing: place and bookmarks come back when you open its PDF' : 'are missing: place and bookmarks come back when you open their PDF'}`] : []),
  ...withNothing(booksWithNothing, booksWithNothing === 1 ? 'has' : 'have'),
  ...(booksHere + booksMissing + booksWithNothing === 0 ? ['There are no books in it'] : []),
  ...(booksSkipped > 0 ? [damaged(booksSkipped)] : []),
];

export const reportTitle = ({ booksFailed }: RestoreReport): string => (booksFailed > 0 ? 'Not everything was restored' : 'Backup restored');

/** What it came to. A line only where it says something. `openBooks`: how many were named as open; the core doesn't say which of them had another place. */
export const reportLines = ({ booksUpdated, booksUnchanged, booksWaiting, booksLeftOut, booksWithNothing, booksSkipped, booksFailed, bookmarksLeftOut, notesLeftOut, notesReplaced, notesNotUsed, openBookKeptPlace, settings }: RestoreReport, openBooks: number): string[] => [
  ...(booksFailed > 0 ? [`${books(booksFailed)} could not be changed and ${booksFailed === 1 ? 'is' : 'are'} as before. Restore the backup again to try once more`] : []),
  ...(booksUpdated > 0 ? [`${books(booksUpdated)} restored`] : []),
  ...(booksUnchanged > 0 ? [`${books(booksUnchanged)} had everything already`] : []),
  ...(booksWaiting > 0 ? [`${books(booksWaiting)} ${booksWaiting === 1 ? 'waits for its PDF: open it, and it continues' : 'wait for their PDF: open it, and they continue'} at the old place`] : []),
  ...withNothing(booksWithNothing, 'had'),
  ...(openBookKeptPlace ? [openBooks > 1 ? 'The open books kept their places' : 'The open book kept its place'] : []),
  ...(settings !== null ? ['The settings from the backup are in use'] : []),
  ...(notesReplaced > 0 ? [notesReplaced === 1 ? '1 note here was replaced by the one in the backup, which was changed later' : `${formatCount(notesReplaced)} notes here were replaced by the ones in the backup, which were changed later`] : []),
  ...(notesNotUsed > 0 ? [notesNotUsed === 1 ? '1 note in the backup was not used: its bookmark has another one here' : `${formatCount(notesNotUsed)} notes in the backup were not used: their bookmarks have others here`] : []),
  ...(bookmarksLeftOut > 0 ? [`${formatCount(bookmarksLeftOut)} ${bookmarksLeftOut === 1 ? 'bookmark was' : 'bookmarks were'} left out: there is no room for more`] : []),
  ...(notesLeftOut > 0 ? [`${formatCount(notesLeftOut)} ${notesLeftOut === 1 ? 'note was' : 'notes were'} left out: there is no room for more. The bookmarks are kept`] : []),
  ...(booksLeftOut > 0 ? [`${books(booksLeftOut)} ${booksLeftOut === 1 ? 'was' : 'were'} left out: too many wait for their PDF already. Open some of those PDFs, then restore the backup again`] : []),
  ...(booksSkipped > 0 ? [damaged(booksSkipped)] : []),
];

/** The line in the settings; the empty library says more (`waitingBooksText`). */
export const waitingLine = (count: number): string => (count === 1 ? '1 book waits for its PDF.' : `${books(count)} wait for their PDF.`);

/** The question before what waits is deleted. */
export const forgetWaitingText = (count: number): { title: string; text: string } => (count === 1
  ? { title: 'Forget this book?', text: 'The saved place, the bookmarks with their notes and the name of 1 book that waits for its PDF will be gone. The books in your library stay as they are.' }
  : { title: `Forget these ${books(count)}?`, text: `The saved places, bookmarks with their notes, and names of ${books(count)} that wait for their PDF will be gone. The books in your library stay as they are.` });

export const savedText = ({ books: count, booksLeftOut, waitingLeftOut }: SavedBackup): string => [
  count > 0 ? `Saved, with ${books(count)}.` : 'Saved.',
  ...(count + booksLeftOut === 0 ? ['There are no books in it yet.'] : []),
  ...(booksLeftOut > 0 ? [`${books(booksLeftOut)} ${booksLeftOut === 1 ? "is not in the file: it can't be read, or there was no room for it." : "are not in the file: they can't be read, or there was no room for them."}`] : []),
  ...(waitingLeftOut > 0 ? [`For ${books(waitingLeftOut)} without ${waitingLeftOut === 1 ? 'its' : 'their'} PDF there was no room in the file.`] : []),
].join(' ');
