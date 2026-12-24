import { formatCount } from './numbers.ts';

/** For the empty library: books of a restored backup whose PDF isn't here yet, and what brings them back. */
export const waitingBooksText = (count: number): string => (count === 1
  ? '1 book from a backup waits for its PDF. Open the PDF, and the book continues at the old place.'
  : `${formatCount(count)} books from a backup wait for their PDFs. Open the PDFs, and the books continue at the old place.`);
