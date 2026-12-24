import type { DocumentSummary } from '../types/document';

/** A PDF without a title goes by its file name. */
export const documentTitle = (book: Pick<DocumentSummary, 'title' | 'sourceFileName'>): string => book.title.trim() || book.sourceFileName;
