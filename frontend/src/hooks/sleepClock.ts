import type { SleepChoice } from '../utils/sleepTimer';

/** The sleep timer's choice and how much was heard since. It belongs to the player and goes with it from book to book. Not React. */
export interface SleepClock {
  readonly choice: SleepChoice;
  /** Begins to count anew, or from what was heard already. */
  choose: (choice: SleepChoice, playedMs?: number) => void;
  /** Only time with sound counts. */
  setSounding: (isSounding: boolean) => void;
  playedMs: () => number;
}

export const createSleepClock = (): SleepClock => {
  let choice: SleepChoice = 'off';
  let countedMs = 0;
  let soundingSince: number | null = null;
  const playedMs = () => countedMs + (soundingSince === null ? 0 : performance.now() - soundingSince);
  const countFrom = (ms: number, isSounding: boolean) => {
    countedMs = ms;
    soundingSince = isSounding ? performance.now() : null;
  };
  return {
    get choice() { return choice; },
    choose: (next, heardMs = 0) => {
      choice = next;
      countFrom(heardMs, soundingSince !== null);
    },
    setSounding: (isSounding) => countFrom(playedMs(), isSounding),
    playedMs,
  };
};
