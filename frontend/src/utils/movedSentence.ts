import type { Block, Sentence } from '../types/document';

const sentencesOf = (blocks: readonly Block[]): Sentence[] => blocks.flatMap((block) => ('cue' in block && block.cue ? [block.cue, ...block.sentences] : block.sentences));

/** Another cleaning can put a sentence at the end of the page before or at the start of the next one, no further. */
const PAGES_IN_REACH = 1;

/**
 * Where a sentence stands in the text that was made again: at its words, else at what is nearest to its page. The core moves the place and the
 * bookmarks by a finer rule (`places.rs`); this one is for a note that is open meanwhile. Null: there is no text any more.
 */
export const movedSentence = (before: readonly Block[], now: readonly Block[], sentenceId: number): number | null => {
  const sentences = sentencesOf(now);
  const old = sentencesOf(before).find(({ id }) => id === sentenceId);
  if (old === undefined) return sentences.at(-1)?.id ?? null;
  const pagesTo = ({ pageIndex }: Sentence) => Math.abs(pageIndex - old.pageIndex);
  const byDistance = (a: Sentence, b: Sentence) => pagesTo(a) - pagesTo(b) || Math.abs(a.id - old.id) - Math.abs(b.id - old.id);
  const same = sentences.filter((sentence) => sentence.text === old.text && pagesTo(sentence) <= PAGES_IN_REACH);
  return (same.length > 0 ? same : sentences).toSorted(byDistance)[0]?.id ?? null;
};
