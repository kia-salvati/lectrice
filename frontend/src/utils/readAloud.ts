import type { ReadAloud } from '../types/document';

/** What a new reader hears: the text, with a short cue in place of code and tables. */
export const TEXT_ONLY: ReadAloud = { skippedBlocks: false, footnotes: false };

/** The stored setting; anything missing or unreadable counts as off. */
export const parseReadAloud = (stored: string | null): ReadAloud => {
  try {
    const value = JSON.parse(stored ?? 'null') as Partial<ReadAloud> | null;
    return { skippedBlocks: value?.skippedBlocks === true, footnotes: value?.footnotes === true };
  } catch {
    return TEXT_ONLY;
  }
};

/** What an export will read, for its summary line. */
export const readAloudText = ({ skippedBlocks, footnotes }: ReadAloud): string =>
  `code and tables: ${skippedBlocks ? 'read aloud' : 'cue only'}, footnotes: ${footnotes ? 'read aloud' : 'not read'}`;
