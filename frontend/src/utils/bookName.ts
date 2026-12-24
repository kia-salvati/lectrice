import type { DocumentSummary } from '../types/document';

/** The server's limit (`MAX_BOOK_NAME_CHARS`); it cuts what is longer. */
export const MAX_BOOK_NAME_LENGTH = 200;

/** What the PDF itself is called, by its title or else its file name. */
export const pdfOwnName = (book: Pick<DocumentSummary, 'pdfTitle' | 'sourceFileName'>): string => book.pdfTitle.trim() || book.sourceFileName;

/**
 * What to ask the server for: a name, null for the PDF's own one (typed out, too), or undefined when there is nothing to
 * change. An empty name is the caller's to refuse.
 */
export const nameToSave = (book: Pick<DocumentSummary, 'title' | 'pdfTitle' | 'sourceFileName'>, typed: string): string | null | undefined => {
  const name = typed.trim().replace(/\s+/g, ' ');
  const hasOwnName = book.title !== book.pdfTitle;
  if (name === pdfOwnName(book)) return hasOwnName ? null : undefined;
  return name === book.title ? undefined : name;
};
