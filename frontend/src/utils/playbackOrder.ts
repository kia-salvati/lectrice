import type { Block, BookText, ReadAloud, Sentence, SpokenLength } from '../types/document';
import { isSkippedBlock } from './blocks.ts';
import { NO_LENGTH, countChars, lengthBetween, pauseBetween, secondsToHear, withSentence } from './timeLeft.ts';
import type { Pace } from './timeLeft.ts';

/**
 * What playback reads, in order, for one `ReadAloud` setting. Built once per (text, readAloud).
 * Rule for a skipped block (code, table, caption): skippedBlocks off → its cue if it has one, else nothing;
 * on → its own sentences (never the cue). A footnote → its sentences while footnotes is on, else nothing.
 * Every other block → its sentences (a figure has none).
 * Silent sentences (`speechText: ""`) are left out; they stay on screen as normal text.
 */
export interface PlaybackOrder {
  sentenceIds: number[];
  /** Sentence id → position in sentenceIds. */
  positionOf: Map<number, number>;
  /** Block index (position in document.blocks) of each position in sentenceIds. */
  blockIndexAt: number[];
  /** What is left to hear from sentenceIds[i] to the end. One more at the end: nothing. */
  lengthFrom: SpokenLength[];
  /** Sentence id → PDF page, for every sentence in the order. */
  pageIndexOf: Map<number, number>;
  /** Block index of every sentence in the document, cues included, so any id can be placed. */
  blockIndexOfAny: Map<number, number>;
  /** Silent sentence id (in a block that is read) → position of the next playable sentence, which may be past the end. */
  nextPositionOfSilent: Map<number, number>;
}

/** The sentences a block reads for this setting, silent ones included. */
const readSentences = (block: Block, readAloud: ReadAloud): Sentence[] => {
  if (block.kind === 'footnote') return readAloud.footnotes ? block.sentences : [];
  if (!isSkippedBlock(block) || readAloud.skippedBlocks) return block.sentences;
  return block.cue ? [block.cue] : [];
};

/** The server sends `speechText: ""` for sentences with nothing to say; playing them would only be silence. */
const isSilent = (sentence: Sentence): boolean => sentence.speechText === '';

const spokenChars = (sentence: Sentence): number => countChars(sentence.speechText ?? sentence.text);

export const buildPlaybackOrder = ({ blocks }: BookText, readAloud: ReadAloud): PlaybackOrder => {
  const sentenceIds: number[] = [];
  const blockIndexAt: number[] = [];
  const chars: number[] = [];
  const pageIndexOf = new Map<number, number>();
  const blockIndexOfAny = new Map<number, number>();
  const nextPositionOfSilent = new Map<number, number>();
  blocks.forEach((block, blockIndex) => {
    for (const sentence of block.sentences) blockIndexOfAny.set(sentence.id, blockIndex);
    if ('cue' in block && block.cue) blockIndexOfAny.set(block.cue.id, blockIndex);
    for (const sentence of readSentences(block, readAloud)) {
      if (isSilent(sentence)) {
        nextPositionOfSilent.set(sentence.id, sentenceIds.length);
        continue;
      }
      sentenceIds.push(sentence.id);
      blockIndexAt.push(blockIndex);
      chars.push(spokenChars(sentence));
      pageIndexOf.set(sentence.id, sentence.pageIndex);
    }
  });
  const pauseAfter = (at: number) => {
    if (at === chars.length - 1) return null;
    const [block, next] = [blockIndexAt[at], blockIndexAt[at + 1]];
    return block === next ? 'sentence' : pauseBetween(blocks[block], blocks[next]);
  };
  const lengthFrom = new Array<SpokenLength>(chars.length + 1).fill(NO_LENGTH);
  for (let at = chars.length - 1; at >= 0; at -= 1) lengthFrom[at] = withSentence(lengthFrom[at + 1], chars[at], pauseAfter(at));
  const positionOf = new Map(sentenceIds.map((id, position) => [id, position]));
  return { sentenceIds, positionOf, blockIndexAt, lengthFrom, pageIndexOf, blockIndexOfAny, nextPositionOfSilent };
};

/** First playable sentence in this block or any later one, or null past the end. */
export const firstPlayableFromBlock = (order: PlaybackOrder, blockIndex: number): number | null => {
  const position = order.blockIndexAt.findIndex((at) => at >= blockIndex);
  return position === -1 ? null : order.sentenceIds[position];
};

/**
 * Maps any sentence id onto this order: itself if playable, the next playable one if it is silent,
 * otherwise the first playable sentence from its block on.
 * Used for saved positions, clicks on skipped or silent text, and when a "read aloud" switch changes mid-book.
 * Null: nothing is read from there on.
 */
export const resolvePlayable = (order: PlaybackOrder, sentenceId: number): number | null => {
  if (order.positionOf.has(sentenceId)) return sentenceId;
  const nextPosition = order.nextPositionOfSilent.get(sentenceId);
  if (nextPosition !== undefined) return order.sentenceIds[nextPosition] ?? null;
  const blockIndex = order.blockIndexOfAny.get(sentenceId);
  return blockIndex === undefined ? null : firstPlayableFromBlock(order, blockIndex);
};

/** Where to start: the saved sentence (resolved), or the last one that is read if it stands behind that. Without one that this text has, the first. Null if nothing is playable. */
export const startingSentenceId = (order: PlaybackOrder, lastSentenceId: number | null): number | null => {
  if (lastSentenceId === null || !order.blockIndexOfAny.has(lastSentenceId)) return order.sentenceIds[0] ?? null;
  return resolvePlayable(order, lastSentenceId) ?? order.sentenceIds.at(-1) ?? null;
};

/** Where a book begins to be heard that isn't in the player: its own place (null), and after its last sentence the first one, as with ▶ in the library. */
export const listeningStart = (order: PlaybackOrder, lastSentenceId: number | null): number | null => {
  const isFinished = lastSentenceId !== null && startingSentenceId(order, lastSentenceId) === order.sentenceIds.at(-1);
  return isFinished ? order.sentenceIds[0] : null;
};

/** The playable sentence `offset` steps away (negative = back), or null past either end. */
export const stepFrom = (order: PlaybackOrder, sentenceId: number, offset: number): number | null => {
  const position = order.positionOf.get(sentenceId);
  if (position === undefined) return null;
  return order.sentenceIds[position + offset] ?? null;
};

/**
 * The first sentence of the block that far away. Back first goes to the start of the block one is in, as a player does with
 * tracks. Null past either end.
 */
export const paragraphFrom = (order: PlaybackOrder, sentenceId: number, offset: number): number | null => {
  const position = order.positionOf.get(sentenceId);
  if (position === undefined) return null;
  const starts = order.blockIndexAt.flatMap((block, at) => (at === 0 || order.blockIndexAt[at - 1] !== block ? [at] : []));
  const own = starts.findLastIndex((start) => start <= position);
  const isInside = position > starts[own];
  const target = starts[own + offset + (offset < 0 && isInside ? 1 : 0)];
  return target === undefined ? null : order.sentenceIds[target];
};

/** The current sentence and the next `ahead` playable ones. */
export const prefetchWindow = (order: PlaybackOrder, sentenceId: number, ahead: number): number[] => {
  const position = order.positionOf.get(sentenceId);
  if (position === undefined) return [];
  return order.sentenceIds.slice(position, position + ahead + 1);
};

export const secondsLeft = (order: PlaybackOrder, sentenceId: number, pace: Pace): number => secondsToHear(order.lengthFrom[order.positionOf.get(sentenceId) ?? 0], pace);

/** Position of any sentence id in the order (resolving non-playable ones), or the end for null / nothing playable. */
export const positionOfAny = (order: PlaybackOrder, sentenceId: number | null): number => {
  const resolved = sentenceId === null ? null : resolvePlayable(order, sentenceId);
  return resolved === null ? order.sentenceIds.length : (order.positionOf.get(resolved) ?? order.sentenceIds.length);
};

/** Listening time from one sentence to another (null = the end of the book); 0 when `to` is not after `from`. */
export const secondsBetween = (order: PlaybackOrder, fromSentenceId: number, toSentenceId: number | null, pace: Pace): number => {
  const from = positionOfAny(order, fromSentenceId);
  const to = positionOfAny(order, toSentenceId);
  return to > from ? secondsToHear(lengthBetween(order.lengthFrom[from], order.lengthFrom[to]), pace) : 0;
};
