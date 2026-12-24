import { findSpans } from './fold.ts';

/** No paragraph of a book is this long; one that is gets no marks, so that the page stays quick. */
export const MAX_MARKED_CHARS = 50_000;
/** More marks than anyone looks at in one block. */
export const MAX_MARKS_PER_BLOCK = 1000;

/** A character in one of several pieces of text. */
export interface TextPlace { piece: number; offset: number; }
/** From the first character to the last one, both of them included. */
export interface FoundPlace { first: TextPlace; last: TextPlace; }

/** Where the folded query stands in a text that comes in pieces, also where it runs from one piece into the next. */
export const foundPlaces = (pieces: readonly string[], foldedQuery: string): FoundPlace[] => {
  const pieceStarts: number[] = [];
  let length = 0;
  for (const piece of pieces) {
    pieceStarts.push(length);
    length += piece.length;
  }
  if (length > MAX_MARKED_CHARS) return [];
  let piece = 0;
  /** Asked in the order of the text, so it only ever goes on. */
  const placeOf = (at: number): TextPlace => {
    while (piece + 1 < pieces.length && pieceStarts[piece + 1] <= at) piece += 1;
    return { piece, offset: at - pieceStarts[piece] };
  };
  return findSpans(pieces.join(''), foldedQuery, MAX_MARKS_PER_BLOCK).map(({ start, end }) => ({ first: placeOf(start), last: placeOf(end - 1) }));
};
