/** Back after a jump. The phone has the same rules; `shared-cases/jump-history.json` holds both to them. */
export const FAR_JUMP_SENTENCES = 5;
export const SETTLE_SENTENCES = 3;
export const SETTLE_MS = 30_000;
export const BACK_OFFER_MS = 10_000;

export interface JumpHistory {
  /** The last place of real listening or reading, as a sentence id; null when there is nothing to go back to. */
  backTo: number | null;
  /** Sentences heard to their end since the last far jump. */
  finished: number;
  /** Another number for every far jump: the Back button is offered anew. */
  arrival: number;
}

export const NO_JUMPS: JumpHistory = { backTo: null, finished: 0, arrival: 0 };

export type PlaceChange =
  | { kind: 'step' | 'jump' | 'back'; from: number; to: number }
  /** Playback went on by itself: `from` was heard to its end. */
  | { kind: 'heard'; from: number; to: number };

const forget = (history: JumpHistory): JumpHistory => ({ ...history, backTo: null, finished: 0 });

/** Listening goes on here, so this is the place a next jump leads back to. */
export const settle = forget;

/** `positionOf` places any sentence id in the playing order. */
export const afterPlaceChange = (history: JumpHistory, { kind, from, to }: PlaceChange, positionOf: (sentenceId: number) => number): JumpHistory => {
  const isFar = (a: number, b: number) => Math.abs(positionOf(a) - positionOf(b)) > FAR_JUMP_SENTENCES;
  // Back at the last place that was heard: the one just left was only looked at, so there is no way back to it.
  if (kind === 'back') return forget(history);
  const isFarJump = kind === 'jump' && isFar(from, to);
  const backTo = isFarJump ? history.backTo ?? from : history.backTo;
  if (backTo === null) return history;
  if (!isFar(backTo, to)) return forget(history);
  if (isFarJump) return { backTo, finished: 0, arrival: history.arrival + 1 };
  if (kind !== 'heard') return history;
  const finished = history.finished + 1;
  return finished >= SETTLE_SENTENCES ? settle(history) : { ...history, finished };
};
