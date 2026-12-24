import { firstPlayableFromBlock, paragraphFrom, stepFrom } from './playbackOrder.ts';
import type { PlaybackOrder } from './playbackOrder.ts';

/** Anywhere in the book: a sentence (one that isn't read leads to the next one that is), a block, or a position in the playback order. */
export type JumpTarget = { sentenceId: number } | { blockIndex: number } | { position: number };

/**
 * Everything the reader does to be somewhere else in the book. A step goes to a neighbour, a jump anywhere, back to
 * where the listening was before the last jumps.
 * Playback going on by itself is not a move.
 */
export type Move = { kind: 'step'; by: number; unit?: 'sentence' | 'paragraph' } | ({ kind: 'jump' } & JumpTarget) | { kind: 'back' };

/** The sentence a move asks for, or null when there is nothing there. A jump to a sentence keeps the id it was given, read aloud or not. */
export const moveTarget = (order: PlaybackOrder, currentSentenceId: number | null, move: Exclude<Move, { kind: 'back' }>): number | null => {
  if (move.kind === 'step') {
    if (currentSentenceId === null) return null;
    return move.unit === 'paragraph' ? paragraphFrom(order, currentSentenceId, move.by) : stepFrom(order, currentSentenceId, move.by);
  }
  if ('sentenceId' in move) return move.sentenceId;
  if ('blockIndex' in move) return firstPlayableFromBlock(order, move.blockIndex);
  return order.sentenceIds[move.position] ?? null;
};
