import { useCallback, useState } from 'react';
import { NO_JUMPS, afterPlaceChange, settle } from '../utils/jumpHistory';
import type { JumpHistory } from '../utils/jumpHistory';
import { moveTarget } from '../utils/moves';
import type { Move } from '../utils/moves';
import { positionOfAny, startingSentenceId, stepFrom } from '../utils/playbackOrder';
import type { PlaybackOrder } from '../utils/playbackOrder';

export interface ReadingPlace {
  /** Always a playable sentence of the current order, or null if nothing is playable. */
  currentSentenceId: number | null;
  /** The last sentence was read to its end, and nobody has moved since. */
  ended: boolean;
  /** Where "Back" leads after a jump. */
  jumps: JumpHistory;
  /** Everything that moves the reader goes through here. False when there is nothing to move to. */
  moveTo: (move: Move) => boolean;
  /** Playback goes on to the next sentence. False at the end of the book. */
  advance: () => boolean;
  startOver: () => void;
  /** Play starts so many sentences earlier. Not a move: nobody asked for it. */
  stepBack: (steps: number) => void;
  /** The reader listens on here, so there is no way back from here any more. */
  settleHere: () => void;
}

/** Where the reader is in the book. Knows nothing about sound. */
export const useReadingPlace = (order: PlaybackOrder, savedSentenceId: number | null, isFinished: boolean): ReadingPlace => {
  // The user's last request, which may be any sentence id. The playable current sentence is derived from it,
  // so flipping a "read aloud" switch mid-book needs no extra state: a cue becomes the block's first sentence and back.
  const [requestedSentenceId, setRequestedSentenceId] = useState<number | null>(savedSentenceId);
  const [ended, setEnded] = useState(isFinished);
  const [jumps, setJumps] = useState(NO_JUMPS);
  const currentSentenceId = startingSentenceId(order, requestedSentenceId);

  const moveTo = useCallback((move: Move) => {
    const target = move.kind === 'back' ? jumps.backTo : moveTarget(order, currentSentenceId, move);
    if (target === null) return false;
    if (currentSentenceId !== null) setJumps(afterPlaceChange(jumps, { kind: move.kind, from: currentSentenceId, to: target }, (sentenceId) => positionOfAny(order, sentenceId)));
    setEnded(false);
    setRequestedSentenceId(target);
    return true;
  }, [order, currentSentenceId, jumps]);

  const advance = useCallback(() => {
    const following = currentSentenceId === null ? null : stepFrom(order, currentSentenceId, 1);
    if (currentSentenceId === null || following === null) {
      setEnded(true);
      return false;
    }
    setJumps(afterPlaceChange(jumps, { kind: 'heard', from: currentSentenceId, to: following }, (sentenceId) => positionOfAny(order, sentenceId)));
    setRequestedSentenceId(following);
    return true;
  }, [order, currentSentenceId, jumps]);

  const startOver = useCallback(() => {
    setEnded(false);
    setRequestedSentenceId(order.sentenceIds[0] ?? null);
  }, [order]);

  const stepBack = useCallback((steps: number) => {
    const target = currentSentenceId === null ? null : stepFrom(order, currentSentenceId, -steps);
    if (target !== null) setRequestedSentenceId(target);
  }, [order, currentSentenceId]);

  const settleHere = useCallback(() => setJumps(settle), []);

  return { currentSentenceId, ended, jumps, moveTo, advance, startOver, stepBack, settleHere };
};
