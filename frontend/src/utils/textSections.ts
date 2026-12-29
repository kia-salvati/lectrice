import type { Block } from '../types/document';

/** Some blocks of the text in a row: the index of the first, and the one after the last. */
export interface TextSection { first: number; end: number; }

/** Small enough that a browser builds one in a few milliseconds, large enough that a book of 1,000 pages has only some two hundred. */
const MAX_CHARS = 16_000;
const MAX_BLOCKS = 60;

const lengthOf = (block: Block): number => ('text' in block ? block.text.length : block.sentences.reduce((sum, { text }) => sum + text.length, 0));

export const textSections = (blocks: readonly Block[]): TextSection[] => {
  const sections: TextSection[] = [];
  let first = 0;
  let chars = 0;
  blocks.forEach((block, index) => {
    chars += lengthOf(block);
    if (chars < MAX_CHARS && index + 1 - first < MAX_BLOCKS && index + 1 < blocks.length) return;
    sections.push({ first, end: index + 1 });
    first = index + 1;
    chars = 0;
  });
  return sections;
};

/** The section with this block, or -1. */
export const sectionOf = (sections: readonly TextSection[], blockIndex: number): number => sections.findIndex(({ first, end }) => blockIndex >= first && blockIndex < end);
