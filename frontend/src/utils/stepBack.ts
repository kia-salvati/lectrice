/** The short step back after a long pause. The phone has the same rules; `shared-cases/step-back.json` holds both to them. */
export const LONG_PAUSE_MS = 5 * 60_000;
/** A heading or "Table." alone doesn't bring anyone back into the text. */
export const SHORT_SENTENCE_CHARS = 40;
const MOST_STEPS = 2;

interface StepBackInput {
  /** Since the current place was last heard; null when it wasn't, or when the reader moved since. */
  pausedMs: number | null;
  /** Characters of the sentence so many steps before the current one; null before the book's first. */
  charsBefore: (steps: number) => number | null;
  /** A chapter or section starts at the sentence so many steps before the current one (0: the current one). */
  isPartStart: (steps: number) => boolean;
}

/** How many sentences earlier Play starts: 0, 1 or 2, and never over the start of a chapter or section. */
export const stepsBack = ({ pausedMs, charsBefore, isPartStart }: StepBackInput): number => {
  if (pausedMs === null || pausedMs < LONG_PAUSE_MS) return 0;
  let steps = 0;
  while (steps < MOST_STEPS && !isPartStart(steps)) {
    const chars = charsBefore(steps + 1);
    if (chars === null) break;
    steps += 1;
    if (chars >= SHORT_SENTENCE_CHARS) break;
  }
  return steps;
};
