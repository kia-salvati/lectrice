import type { SleepChoice } from './sleepTimer';
import type { ChapterLabel } from './toc';

/** "30 minutes", "1 hour" */
export const sleepMinutesText = (minutes: number): string => (minutes === 60 ? '1 hour' : `${minutes} minutes`);

/** "End of chapter 7", "End of “Preface”" */
export const endOfChapterText = (chapter: ChapterLabel | null): string => {
  if (chapter === null) return 'End of chapter';
  return chapter.number === null ? `End of “${chapter.name}”` : `End of chapter ${chapter.number}`;
};

interface SleepNow {
  choice: SleepChoice;
  minutesLeft: number | null;
  stopsAt: string;
  chapter: ChapterLabel | null;
}

/** What the closed menu says while the timer is on: short, it stands between − and +. */
export const sleepValueText = ({ choice, minutesLeft }: Pick<SleepNow, 'choice' | 'minutesLeft'>): string => {
  if (choice === 'chapter') return 'Chapter';
  return minutesLeft === 0 ? '< 1 min' : `${minutesLeft} min`;
};

/** The same with everything there is to say, for the tooltip and for screen readers. While it plays, the time of day it stops at is known. */
export const sleepNoteText = ({ choice, minutesLeft, stopsAt, chapter }: SleepNow, isPlaying: boolean): string | undefined => {
  if (choice === 'off') return undefined;
  if (choice === 'chapter') return `Stops at the ${endOfChapterText(chapter).replace(/^E/, 'e')}`;
  if (minutesLeft === 0) return 'Stops after this sentence';
  return isPlaying ? `Stops at ${stopsAt}` : 'Counts while a book is read';
};

/** Said after a press on − , + or "+15 min". */
export const sleepAnnouncement = (choice: SleepChoice): string => `Sleep timer: ${typeof choice === 'number' ? `${choice} minutes` : 'off'}`;

/** The pill's part: `text` beside the moon, and `spoken` for a screen reader. Null while the timer is off. */
export interface SleepPart { text: string; spoken: string; }

export const sleepPart = (choice: SleepChoice, minutesLeft: number | null): SleepPart | null => {
  if (choice === 'off') return null;
  if (choice === 'chapter') return { text: '', spoken: 'Sleep timer: end of chapter' };
  return minutesLeft === null || minutesLeft === 0 ? { text: '', spoken: 'Sleep timer: after this sentence' } : { text: `${minutesLeft} min`, spoken: `Sleep timer: ${minutesLeft} min left` };
};
