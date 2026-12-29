/** How long a title may be on the computer; the phone has room for 28. */
export const SHORT_TITLE_MAX = 40;

const DIVIDING_SIGN = /:| - |–|—|\(/g;
/** A time or a verse: "10:30". No lookbehind in one pattern: older WebKit can't read it, and then not the page either. */
const isBetweenDigits = (title: string, at: number): boolean => title[at] === ':' && /\p{Nd}$/u.test(title.slice(0, at)) && /^\p{Nd}/u.test(title.slice(at + 1));
/** Fewer signs than this don't say which book it is. */
const ENOUGH = 8;
const ELLIPSIS = '…';

const lengthOf = (text: string): number => [...text].length;
const withoutEnd = (text: string): string => text.replace(/[\s,;]+$/, '');

/** The shortest part before a dividing sign that says enough. */
const mainPart = (title: string): string | undefined => [...title.matchAll(DIVIDING_SIGN)].filter(({ index }) => !isBetweenDigits(title, index)).map(({ index }) => title.slice(0, index).trimEnd()).find((part) => lengthOf(part) >= ENOUGH);

const beginning = (title: string, max: number): string => {
  const signs = [...title];
  const room = signs.slice(0, max - 1).join('');
  const isWordEnd = /\s/.test(signs[max - 1]);
  const words = withoutEnd(isWordEnd ? room : room.slice(0, Math.max(0, room.search(/\s\S*$/))));
  if (lengthOf(words) >= ENOUGH) return words + ELLIPSIS;
  // Signs that are drawn as one stay together: a letter with its accent, an emoji made of several.
  let end = 0;
  for (const { index, segment } of new Intl.Segmenter('en', { granularity: 'grapheme' }).segment(title)) {
    if (index + segment.length > room.length) break;
    end = index + segment.length;
  }
  return withoutEnd(title.slice(0, end)) + ELLIPSIS;
};

/**
 * A book's name where there is little room: whole if it fits, else the part before a sign that divides it, else its first words.
 * The phone has the same rule (`shared-cases/short-title.json`). Lengths are counted in code points. What is spoken gets the whole title.
 */
export const shortTitle = (title: string, max: number = SHORT_TITLE_MAX): string => {
  const whole = title.trim();
  if (lengthOf(whole) <= max) return whole;
  const part = mainPart(whole);
  return part !== undefined && lengthOf(part) <= max ? part : beginning(whole, max);
};
