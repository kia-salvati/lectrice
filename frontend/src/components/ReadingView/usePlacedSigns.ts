import { useLayoutEffect } from 'react';
import type { RefObject } from 'react';
import { signSlots } from '../../utils/signSlots';

/** Half the first line of a box, for its sign. */
const BOX_LINE_HALF_PX = 16;

/** The middle of the line the sign's sentence starts in; a code or table box has no sentences on the page and shows its sign at its top. */
const middleOf = (sign: HTMLElement, block: HTMLElement, blockTop: number): number => {
  const line = block.querySelector(`[data-sentence-id="${sign.dataset.bookmarkOf}"]`)?.getClientRects()[0];
  return line ? (line.top + line.bottom) / 2 - blockTop : BOX_LINE_HALF_PX;
};

interface PlacedBlock { signs: HTMLElement[]; places: { middle: number; isSaved: boolean }[]; }

const measure = (block: HTMLElement): PlacedBlock => {
  const signs = Array.from(block.querySelectorAll<HTMLElement>('[data-sign]'));
  const { top } = block.getBoundingClientRect();
  return { signs, places: signs.map((sign) => ({ middle: middleOf(sign, block, top), isSaved: sign.dataset.sign !== 'empty' })) };
};

const placeSigns = ({ signs, places }: PlacedBlock): void => {
  const slots = signSlots(places);
  signs.forEach((sign, at) => {
    const { slot, last } = slots[at];
    sign.toggleAttribute('data-shares-line', last > 0);
    sign.style.setProperty('--line', `${places[at].middle}px`);
    sign.style.setProperty('--slot', String(slot));
    sign.style.setProperty('--last', String(Math.max(1, last)));
  });
};

/**
 * One for all blocks: it hands over what is new or has another size together, before the browser paints. All are measured first and
 * written to afterwards. In turn, each block would have the browser lay out the text again: 5 seconds for 500 bookmarks in a long book.
 */
let blocks: ResizeObserver | null = null;
const observer = (): ResizeObserver => (blocks ??= new ResizeObserver((entries) => entries.map(({ target }) => measure(target as HTMLElement)).forEach(placeSigns)));

const blocksWithSigns = new Set<HTMLElement>();

/** Other letters or more room between the words: a sentence may begin in another line although its block is as large as before. */
export const placeSignsAgain = (section: HTMLElement): void => blocksWithSigns.forEach((block) => {
  if (!section.contains(block)) return;
  // Whatever is observed anew is handed over once, after the next layout.
  observer().unobserve(block);
  observer().observe(block);
});

/**
 * Puts the bookmark signs of a block beside their lines, before it is painted, and again when its lines may break elsewhere.
 * Measured, because anything in the text that would hold a sign to its line moves the words beside it a little.
 */
export const usePlacedSigns = (blockRef: RefObject<HTMLElement | null>, hasSigns: boolean): void => {
  // After every drawing of the block: its signs may be others.
  useLayoutEffect(() => {
    const block = blockRef.current;
    if (!block || !hasSigns) return;
    observer().observe(block);
    blocksWithSigns.add(block);
    return () => {
      observer().unobserve(block);
      blocksWithSigns.delete(block);
    };
  });
};
