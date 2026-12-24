import type { SleepChoice, SleepMinutes } from './sleepTimer';
import type { ChapterLabel } from './toc';

/** "30 minutes", "1 hour" */
export const sleepMinutesText = (minutes: SleepMinutes): string => (minutes === 60 ? '1 hour' : `${minutes} minutes`);

/** "End of chapter 7", "End of “Preface”" */
export const endOfChapterText = (chapter: ChapterLabel | null): string => {
  if (chapter === null) return 'End of chapter';
  return chapter.number === null ? `End of “${chapter.name}”` : `End of chapter ${chapter.number}`;
};

/** What the closed menu says while time runs. */
export const sleepLineText = ({ minutesLeft, stopsAt }: { minutesLeft: number | null; stopsAt: string }, isPlaying: boolean): string => {
  if (minutesLeft === 0) return 'Stops after this sentence';
  return isPlaying ? `Stops at ${stopsAt}` : `${minutesLeft} min left`;
};

/** The pill's part: `text` beside the moon, and `spoken` for a screen reader. Null while the timer is off. */
export interface SleepPart { text: string; spoken: string; }

export const sleepPart = (choice: SleepChoice, minutesLeft: number | null): SleepPart | null => {
  if (choice === 'off') return null;
  if (choice === 'chapter') return { text: '', spoken: 'Sleep timer: end of chapter' };
  return minutesLeft === null || minutesLeft === 0 ? { text: '', spoken: 'Sleep timer: after this sentence' } : { text: `${minutesLeft} min`, spoken: `Sleep timer: ${minutesLeft} min left` };
};
