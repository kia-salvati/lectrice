/**
 * Text as the search compares it: small letters, no accents, plain quotes and dashes, one space for any gap. The core has
 * its own (`lectrice-domain/src/search.rs`), which decides what is found in the text; this one is for chapter titles and
 * for marking the words on the page.
 */
export interface FoldedText {
  text: string;
  /** Where each folded character comes from in the original: its start, and the end of what it stands for. */
  starts: number[];
  ends: number[];
}

const MARKS = /\p{M}/gu;
/** Soft hyphens and characters without a width. */
const INVISIBLE = /[\u00ad\u200b-\u200d\u2060\ufeff]/u;
const SPACE = /\s/u;
const LOOKALIKES: readonly [plain: string, signs: string][] = [["'", '‘’‚‛′'], ['"', '“”„‟«»″'], ['-', '‐‑‒–—―−']];
const PLAIN: ReadonlyMap<string, string> = new Map(LOOKALIKES.flatMap(([plain, signs]) => [...signs].map((sign) => [sign, plain] as const)));

export const foldText = (original: string): FoldedText => {
  // Joined at the end: looking at a text while it grows makes some engines copy all of it each time.
  const pieces: string[] = [];
  const starts: number[] = [];
  const ends: number[] = [];
  let endsWithSpace = true;
  let at = 0;
  for (const sign of original) {
    const start = at;
    at += sign.length;
    if (INVISIBLE.test(sign)) continue;
    if (SPACE.test(sign)) {
      if (!endsWithSpace) {
        pieces.push(' ');
        starts.push(start);
        ends.push(at);
        endsWithSpace = true;
      }
      continue;
    }
    const plain = (PLAIN.get(sign) ?? sign).normalize('NFKD').replace(MARKS, '').toLowerCase().replace(MARKS, '');
    // An accent written as a sign of its own belongs to the letter before it.
    if (plain === '') {
      if (ends.length > 0) ends[ends.length - 1] = at;
      continue;
    }
    for (let unit = 0; unit < plain.length; unit += 1) {
      starts.push(start);
      ends.push(at);
    }
    pieces.push(plain);
    endsWithSpace = plain.endsWith(' ');
  }
  return { text: pieces.join(''), starts, ends };
};

export const foldQuery = (query: string): string => foldText(query).text.trim();

export interface Span { start: number; end: number; }

/** The places of the folded query in the text, as positions in the original; the first `limit` of them. */
export const findSpans = (original: string, foldedQuery: string, limit = Infinity): Span[] => {
  if (foldedQuery === '') return [];
  const { text, starts, ends } = foldText(original);
  const spans: Span[] = [];
  for (let at = text.indexOf(foldedQuery); at !== -1 && spans.length < limit; at = text.indexOf(foldedQuery, at + foldedQuery.length)) {
    spans.push({ start: starts[at], end: ends[at + foldedQuery.length - 1] });
  }
  return spans;
};
