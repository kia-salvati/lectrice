import type { DocumentId } from '../types/document';

const pdfs = (count: number): string => `${count} ${count === 1 ? 'PDF' : 'PDFs'}`;

/** "2 of 5 PDFs" */
export const progressText = (number: number, total: number): string => `${number} of ${pdfs(total)}`;

/** "Adding 5 PDFs" */
export const addingText = (total: number): string => `Adding ${pdfs(total)}`;

export interface AddedPdfs {
  /** New in the library. */
  count: number;
  /** They were there before. */
  known: number;
  fileName: string;
  /** The one that "Open" leads to; null for several. */
  documentId: DocumentId | null;
}

/** The same file twice is one book. */
export const addedPdfs = (books: readonly { documentId: DocumentId; fileName: string; wasThere: boolean }[]): AddedPdfs => {
  const all = new Set(books.map(({ documentId }) => documentId));
  const count = new Set(books.filter(({ wasThere }) => !wasThere).map(({ documentId }) => documentId)).size;
  return { count, known: all.size - count, fileName: books[0].fileName, documentId: all.size === 1 ? books[0].documentId : null };
};

const were = (count: number): string => (count === 1 ? 'was' : 'were');

type Counted = Pick<AddedPdfs, 'count' | 'known' | 'fileName'>;

/** The name of a single file can be long, and in letters that run the other way. */
export const addedNewsParts = ({ count, known, fileName }: Counted): { name: string | null; words: string } => {
  if (count + known === 1) return { name: fileName, words: known === 0 ? 'was added' : 'is already in your library' };
  if (count === 0) return { name: null, words: `${pdfs(known)} are already in your library` };
  const added = `${pdfs(count)} ${were(count)} added`;
  return { name: null, words: known === 0 ? added : `${added}. ${known} ${were(known)} in your library already.` };
};

/** "garden.pdf was added", "garden.pdf is already in your library", "5 PDFs were added", "3 PDFs were added. 2 were in your library already." */
export const addedNewsText = (added: Counted): string => {
  const { name, words } = addedNewsParts(added);
  return name === null ? words : `${name} ${words}`;
};

/** "1 of 5 PDFs could not be opened" */
export const failedText = (failed: number, total: number): string => `${progressText(failed, total)} could not be opened`;

/** While the queue runs. */
export const tooManyText = (maxAtOnce: number): string => `Lectrice takes ${maxAtOnce} files at a time. The first ${maxAtOnce} are being added.`;

/** Once it is through: "10 files were left out. …" */
export const leftOutText = (leftOut: number, maxAtOnce: number): string => `${leftOut === 1 ? '1 file was' : `${leftOut} files were`} left out. Lectrice takes ${maxAtOnce} files at a time.`;
