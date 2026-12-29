import type { DocumentSummary, ReadAloud } from '../types/document';
import { formatCount, formatPages, formatPercent } from './numbers.ts';
import { percentRead } from './progress.ts';
import { formatRelativeTime, formatRoughTime } from './time.ts';
import { lengthLeft, secondsToHear } from './timeLeft.ts';
import type { Pace } from './timeLeft.ts';

/** Where a book stands: in the list as the server knows it, or as the player has it. */
export type BookProgress =
  | { state: 'new'; seconds: number | null }
  /** `seconds`: what is left; null while it isn't known. */
  | { state: 'started'; percent: number; seconds: number | null }
  | { state: 'finished' };

export const bookProgress = (book: DocumentSummary, readAloud: ReadAloud, pace: Pace): BookProgress => {
  const { reading, lastSentenceId, sentenceCount } = book;
  const seconds = reading && secondsToHear(lengthLeft(reading, readAloud), pace);
  const percent = percentRead(lastSentenceId, sentenceCount);
  if (percent === null) return { state: 'new', seconds };
  return (reading?.isFinished ?? percent === 100) ? { state: 'finished' } : { state: 'started', percent, seconds };
};

/** "New", "34 %", "Finished" */
export const progressWord = (progress: BookProgress): string => {
  if (progress.state === 'started') return formatPercent(progress.percent);
  return progress.state === 'new' ? 'New' : 'Finished';
};

/** "3 h 55 min left", "under a minute left"; "about 6 h" for a whole book. Null: not known, or nothing to hear. */
export const progressTime = (progress: BookProgress): string | null => {
  if (progress.state === 'finished' || progress.seconds === null || progress.seconds === 0) return null;
  const time = formatRoughTime(progress.seconds);
  if (progress.state === 'new') return time === null ? 'under a minute' : `about ${time}`;
  return time === null ? 'under a minute left' : `${time} left`;
};

/** "589 pages · 3 h 55 min left". Without a time it says when the book was opened. */
export const bookFacts = ({ pageCount, lastOpenedAt }: Pick<DocumentSummary, 'pageCount' | 'lastOpenedAt'>, timeText: string | null, now: Date): string =>
  `${formatPages(pageCount)} · ${timeText ?? `opened ${formatRelativeTime(lastOpenedAt, now)}`}`;

/** Over the list while "Find a book" has words in it. */
export const booksFoundText = (count: number): string => {
  if (count === 0) return 'No book found';
  return `${formatCount(count)} ${count === 1 ? 'book' : 'books'} found`;
};
