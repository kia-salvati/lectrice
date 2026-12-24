import { firstBlockBelow } from './blocksInView.ts';

const isInView = (element: Element): boolean => {
  const { top, bottom } = element.getBoundingClientRect();
  return bottom > 0 && top < window.innerHeight;
};

const firstBlockInView = (): Element | null => {
  const blocks = document.querySelectorAll('[data-block-index]');
  return blocks[firstBlockBelow(blocks, 0)] ?? null;
};

/** The sentence being read, or, scrolled away from it, the first text in the window. Null outside a book. */
const placeToKeep = (): Element | null => {
  const reading = document.querySelector('[data-sentence-id][aria-current]');
  return reading !== null && isInView(reading) ? reading : firstBlockInView();
};

/** Later frames, too: blocks that come into view give up their estimated height for the real one. */
const FRAMES_TO_SETTLE = 3;

/** Changes how large the text is while what the reader looks at stays at the same height in the window. */
export const keepPlaceWhile = (change: () => void): void => {
  const place = placeToKeep();
  if (place === null) {
    change();
    return;
  }
  const { top } = place.getBoundingClientRect();
  const putBack = () => window.scrollBy({ top: place.getBoundingClientRect().top - top, behavior: 'instant' });
  change();
  putBack();
  let framesLeft = FRAMES_TO_SETTLE;
  const settle = () => {
    putBack();
    framesLeft -= 1;
    if (framesLeft > 0) requestAnimationFrame(settle);
  };
  requestAnimationFrame(settle);
};
