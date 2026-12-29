import type { Block } from '../types/document';
import { firstTextBlockBelow } from './blocksInView.ts';

/** The first sentence of the text that ends below this height in the window; null when nothing does. */
export const firstSentenceBelow = (page: ParentNode, blocks: readonly Block[], height: number): number | null => {
  const block = firstTextBlockBelow(page, height);
  if (block === undefined) return null;
  const sentences = Array.from(block.querySelectorAll<HTMLElement>('[data-sentence-id]'));
  const inView = sentences.find((sentence) => sentence.getBoundingClientRect().bottom > height);
  if (inView) return Number(inView.dataset.sentenceId);
  // Code, a table or a picture: its sentences have no elements of their own.
  const from = Number((block as HTMLElement).dataset.blockIndex);
  for (const { sentences: own } of blocks.slice(from)) if (own.length > 0) return own[0].id;
  return null;
};
