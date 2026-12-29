import type { BookRemovalFacts } from '../commands/types.ts';
import { formatCount } from '../../utils/numbers.ts';
import { formatSpace } from './format.ts';

const MAX_NAMED = 2;

/** What the card with "Undo" says; `titles` in the order they were removed. */
export const removedText = (titles: readonly string[]): string => (titles.length > MAX_NAMED
  ? `Removed ${formatCount(titles.length)} books`
  : `Removed ${titles.map((title) => `“${title}”`).join(' and ')}`);

/** What the question says; `keptExports` is null when no finished audiobook of the book is in Lectrice. */
export interface RemovalText { body: string; unfinishedExport: string | null; voiceStops: string | null; keptExports: { deleteLabel: string; note: string } | null; }

export const removalText = (facts: BookRemovalFacts | null, stopsVoice: boolean): RemovalText => {
  const frees = facts === null ? '' : `, and frees about ${formatSpace(facts.freedBytes)}`;
  const several = (facts?.exportFiles ?? 0) > 1;
  return {
    body: `This removes the book with its reading place, its bookmarks and notes, any name you gave it and its audio from this computer${frees}. You can open the PDF again later.`,
    unfinishedExport: facts?.hasUnfinishedExport ? 'Its unfinished export is cancelled.' : null,
    voiceStops: stopsVoice ? 'The voice stops reading it.' : null,
    keptExports: facts === null || facts.exportFiles === 0 ? null : {
      deleteLabel: several
        ? `Also delete its ${facts.exportFiles} exported audiobooks (${formatSpace(facts.exportBytes)})`
        : `Also delete its exported audiobook (${formatSpace(facts.exportBytes)})`,
      note: `Otherwise ${several ? 'they stay' : 'it stays'} in Lectrice, under Export when you open this PDF again.`,
    },
  };
};
