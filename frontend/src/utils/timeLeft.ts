import type { Block, ReadAloud, ReadingProgress, SpokenLength } from '../types/document';

/** How long it is quiet after a sentence. */
export type PauseStyle = 'short' | 'natural' | 'long';
/** What comes after a sentence, and with it how long the pause is. */
export type PauseKind = 'sentence' | 'paragraph' | 'title';

/** The core decides about the sound (`pauses.rs`); these numbers are for the time that is left. `shared-cases/pauses.json` and `time-left.json` hold them to it. */
export const QUIET_MS: Record<PauseStyle, Record<PauseKind, number>> = {
  short: { sentence: 150, paragraph: 150, title: 150 },
  natural: { sentence: 400, paragraph: 700, title: 850 },
  long: { sentence: 650, paragraph: 1050, title: 1100 },
};
/** So much of the quiet is in the clips themselves. */
export const QUIET_IN_CLIPS_MS = 150;
/** At 1×. Commas are part of it, so it depends on the pauses. */
export const CHARS_PER_SECOND: Record<PauseStyle, number> = { short: 18, natural: 17.5, long: 17 };

export const NO_LENGTH: SpokenLength = { chars: 0, sentenceBreaks: 0, paragraphBreaks: 0, titleBreaks: 0 };

/** The pause between the last sentence that is read in one block and the first in the next. Within a block it is `sentence`. */
export const pauseBetween = (block: Pick<Block, 'kind'>, next: Pick<Block, 'kind'>): PauseKind => {
  if (block.kind === 'heading' || next.kind === 'heading') return 'title';
  return block.kind === 'listItem' && next.kind === 'listItem' ? 'sentence' : 'paragraph';
};

const combine = (a: SpokenLength, b: SpokenLength, sign: 1 | -1): SpokenLength => ({
  chars: a.chars + sign * b.chars,
  sentenceBreaks: a.sentenceBreaks + sign * b.sentenceBreaks,
  paragraphBreaks: a.paragraphBreaks + sign * b.paragraphBreaks,
  titleBreaks: a.titleBreaks + sign * b.titleBreaks,
});

/** One sentence and the pause after it, if anything comes after it. */
export const withSentence = (length: SpokenLength, chars: number, pause: PauseKind | null): SpokenLength => combine(length, { chars, sentenceBreaks: pause === 'sentence' ? 1 : 0, paragraphBreaks: pause === 'paragraph' ? 1 : 0, titleBreaks: pause === 'title' ? 1 : 0 }, 1);

export const lengthBetween = (from: SpokenLength, to: SpokenLength): SpokenLength => combine(from, to, -1);

const SURROGATE_PAIRS = /[\ud800-\udbff][\udc00-\udfff]/g;
/** In code points, as the core counts. */
export const countChars = (text: string): number => text.length - (text.match(SURROGATE_PAIRS)?.length ?? 0);

/** How it is listened to. */
export interface Pace {
  pauses: PauseStyle;
  /** 1.1 at 1.1×. */
  rate: number;
}

/** How long it takes to hear. */
export const secondsToHear = (length: SpokenLength, { pauses, rate }: Pace): number => {
  const quiet = QUIET_MS[pauses];
  const added = length.sentenceBreaks * (quiet.sentence - QUIET_IN_CLIPS_MS) + length.paragraphBreaks * (quiet.paragraph - QUIET_IN_CLIPS_MS) + length.titleBreaks * (quiet.title - QUIET_IN_CLIPS_MS);
  return (length.chars / CHARS_PER_SECOND[pauses] + added / 1000) / rate;
};

/** What is left of a book in the library, with what is read besides its text. */
export const lengthLeft = ({ left }: ReadingProgress, { skippedBlocks, footnotes }: ReadAloud): SpokenLength => {
  const text = combine(left.text, skippedBlocks ? left.skipped : left.cues, 1);
  return footnotes ? combine(text, left.footnotes, 1) : text;
};
