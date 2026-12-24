import type { DamagedBook } from '../types/document.ts';

const MAX_NAMED = 3;
const LIST = new Intl.ListFormat('en', { type: 'conjunction' });

/** What helps when a book's saved data is damaged, wherever the page tells about it. */
export const repairText = (count: number): string => (count === 1
  ? 'Add its PDF again to repair it. Your place, bookmarks and the book’s name are kept where possible.'
  : 'Add their PDFs again to repair them. Your places, bookmarks and the books’ names are kept where possible.');

/** With the file unless it has the same name, because that is what the reader has to find; null when nothing of either could be read. */
const nameOf = ({ title, sourceFileName }: DamagedBook): string | null => {
  const shown = title?.trim() || sourceFileName;
  if (!shown) return null;
  const saysTheFile = !sourceFileName || shown === sourceFileName || `${shown}.pdf` === sourceFileName;
  return saysTheFile ? `“${shown}”` : `“${shown}” (${sourceFileName})`;
};

/** One line for all of them: "The saved data of “The Bird Atlas” (bird-atlas.pdf) is damaged. Add …" */
export const damagedBooksText = (books: readonly DamagedBook[]): string => {
  const named = books.map(nameOf).filter((name) => name !== null).slice(0, MAX_NAMED);
  const others = books.length - named.length;
  const unnamed = others === 1 ? 'one book' : `${others} books`;
  const rest = others === 0 ? [] : [named.length === 0 ? unnamed : `${others} more`];
  return `The saved data of ${LIST.format([...named, ...rest])} is damaged. ${repairText(books.length)}`;
};
