/** The sleep timer's rules, the phone's too: `shared-cases/sleep-timer.json` holds both to them. */
export const SLEEP_MINUTES: readonly number[] = [15, 30, 45, 60];
export const MAX_SLEEP_MINUTES = 180;
/** A number: so many whole minutes, 1 to `MAX_SLEEP_MINUTES`. */
export type SleepChoice = 'off' | 'chapter' | number;

/** The last sentence gets quieter over this long, or over all of it when it is shorter. */
export const SLEEP_FADE_MS = 3000;

const MS_PER_MINUTE = 60_000;

/** How much playing time is left; null when the timer doesn't count time. */
export const sleepMsLeft = (choice: SleepChoice, playedMs: number): number | null => (typeof choice === 'number' ? Math.max(0, choice * MS_PER_MINUTE - playedMs) : null);

export const toMinutesLeft = (msLeft: number): number => Math.ceil(msLeft / MS_PER_MINUTE);

/** The timer goes with the player into another book. "End of chapter" then means that book's chapter, so it is over where there are none. */
export const sleepInOtherBook = (choice: SleepChoice, hasChapters: boolean): SleepChoice => (choice === 'chapter' && !hasChapters ? 'off' : choice);

/** − and + go to the next of these. */
const SLEEP_STEP_MINUTES = 5;
/** "+15 min" */
export const SLEEP_ADDED_MINUTES = 15;
export type SleepPress = 'less' | 'more' | 'add';

/** What − , + or "+15 min" sets while so many minutes are left (null: no time is counted). The new time begins at once. */
export const sleepAfterPress = (minutesLeft: number | null, press: SleepPress): SleepChoice => {
  const minutes = minutesLeft ?? 0;
  if (press === 'less') return minutes <= SLEEP_STEP_MINUTES ? 'off' : (Math.ceil(minutes / SLEEP_STEP_MINUTES) - 1) * SLEEP_STEP_MINUTES;
  const wanted = press === 'add' ? minutes + SLEEP_ADDED_MINUTES : (Math.floor(minutes / SLEEP_STEP_MINUTES) + 1) * SLEEP_STEP_MINUTES;
  return Math.min(MAX_SLEEP_MINUTES, wanted);
};

interface StopInput {
  choice: SleepChoice;
  /** Time with sound since the timer was set. */
  playedMs: number;
  /** How long the sentence that plays is still heard. */
  sentenceMsLeft: number;
  /** The sentence after the one that plays; null at the end of the book. */
  nextSentenceId: number | null;
  /** Where the current chapter ends; null when it goes to the end of the book. */
  chapterEndSentenceId: number | null;
}

/** Whether playback pauses once the sentence that plays now has ended: the time will be up by then. Known before the end, so that the sentence can fade. */
export const stopsAfterSentence = ({ choice, playedMs, sentenceMsLeft, nextSentenceId, chapterEndSentenceId }: StopInput): boolean => {
  if (choice === 'off') return false;
  if (choice === 'chapter') return nextSentenceId === null || (chapterEndSentenceId !== null && nextSentenceId >= chapterEndSentenceId);
  return choice * MS_PER_MINUTE - playedMs <= sentenceMsLeft;
};

/** 1 until `spanMs` before the end, then evenly down to 0. */
export const fadeVolume = (leftMs: number, spanMs: number): number => (spanMs <= 0 ? 0 : Math.min(1, Math.max(0, leftMs / spanMs)));
