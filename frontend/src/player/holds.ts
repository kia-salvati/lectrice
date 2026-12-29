/** What has the heard book wait: a note is being written, or a voice sample is heard. */
export type Hold = 'note' | 'sample';

/** How many parts of the page hold it. */
const held: Record<Hold, number> = { note: 0, sample: 0 };

export const isHeldBy = (what: Hold): boolean => held[what] > 0;
export const isHeld = (): boolean => isHeldBy('note') || isHeldBy('sample');

/** Answers how to let go of it. */
export const hold = (what: Hold): (() => void) => {
  held[what] += 1;
  return () => {
    held[what] -= 1;
  };
};
