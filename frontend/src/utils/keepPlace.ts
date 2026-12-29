import { firstTextBlockBelow } from './blocksInView.ts';

const isInView = (element: Element): boolean => {
  const { top, bottom } = element.getBoundingClientRect();
  return bottom > 0 && top < window.innerHeight;
};

/** The sentence being read, or, scrolled away from it, the first text in the window. Undefined outside a book. */
const placeToKeep = (): Element | undefined => {
  const reading = document.querySelector('[data-sentence-id][aria-current]');
  return reading !== null && isInView(reading) ? reading : firstTextBlockBelow(document, 0);
};

/** Puts the place back to its height in the window, and says how far it still is from there: a page is scrolled by whole pixels, and not past its ends. */
export type PutBack = () => number;

/** Remembers the height at which what the reader looks at stands in the window. */
export const holdPlace = (): PutBack => {
  const place = placeToKeep();
  if (place === undefined) return () => 0;
  const { top } = place.getBoundingClientRect();
  const offset = () => place.getBoundingClientRect().top - top;
  return () => {
    const by = Math.round(offset());
    if (by !== 0) window.scrollBy({ top: by, behavior: 'instant' });
    return offset();
  };
};
