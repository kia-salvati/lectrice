import { useEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { textBlocksBetween } from '../../utils/blocksInView';
import './foundHere.css';
import { foundRanges } from './foundRanges';

/** `::highlight(found)` in the article's stylesheet. */
const HIGHLIGHT_NAME = 'found';
const HERE_NAME = 'found-here';
/** Marked above and below the window, too, as a share of its height. */
const NEAR_VIEW_SHARE = 0.5;
/** Then a key press or a click gets its turn. */
const SLICE_MS = 8;

/** One of the places found: the how manieth in its block, counted from 0. */
export interface PlaceInBlock { blockIndex: number; nthInBlock: number; }

/**
 * Underlines the words that were found in the blocks near the view, and marks the one place that is shown. The browser draws the marks
 * over the text (CSS Custom Highlight), so nothing in the page changes. A web view that can't do that shows the list only. It works in
 * short slices: what is typed or pressed next never waits for it.
 */
export const useFoundMarks = (articleRef: RefObject<HTMLElement | null>, foldedQuery: string, here: PlaceInBlock | null): void => {
  const hereRef = useRef(here);
  const markSoonRef = useRef(() => {});

  useEffect(() => {
    const article = articleRef.current;
    if (foldedQuery === '' || !article || !('highlights' in CSS)) return;
    const rangesOf = new Map<Element, Range[]>();
    const marks = new Highlight();
    const hereMark = new Highlight();
    hereMark.priority = 1;
    CSS.highlights.set(HIGHLIGHT_NAME, marks);
    CSS.highlights.set(HERE_NAME, hereMark);
    let timer: ReturnType<typeof setTimeout> | undefined;

    const markHere = () => {
      hereMark.clear();
      if (hereRef.current === null) return;
      const { blockIndex, nthInBlock } = hereRef.current;
      const block = [...rangesOf.keys()].find((near) => near.matches(`[data-block-index="${blockIndex}"]`));
      const range = block && rangesOf.get(block)?.[nthInBlock];
      if (range) hereMark.add(range);
    };
    const markNearView = () => {
      timer = undefined;
      const margin = window.innerHeight * NEAR_VIEW_SHARE;
      const near = textBlocksBetween(article, -margin, window.innerHeight + margin);
      for (const [block, ranges] of rangesOf) {
        if (near.includes(block)) continue;
        ranges.forEach((range) => marks.delete(range));
        rangesOf.delete(block);
      }
      const started = performance.now();
      for (const block of near) {
        if (rangesOf.has(block)) continue;
        if (performance.now() - started > SLICE_MS) {
          markSoon();
          break;
        }
        const ranges = foundRanges(block, foldedQuery);
        rangesOf.set(block, ranges);
        ranges.forEach((range) => marks.add(range));
      }
      markHere();
    };
    const markSoon = () => { timer ??= setTimeout(markNearView); };
    markSoonRef.current = markSoon;

    // The article's height changes with the text size and the window's width, which bring other blocks near without a scroll.
    const sizes = new ResizeObserver(markSoon);
    sizes.observe(article);
    window.addEventListener('scroll', markSoon, { passive: true });
    return () => {
      markSoonRef.current = () => {};
      clearTimeout(timer);
      sizes.disconnect();
      window.removeEventListener('scroll', markSoon);
      CSS.highlights.delete(HIGHLIGHT_NAME);
      CSS.highlights.delete(HERE_NAME);
    };
  }, [articleRef, foldedQuery]);

  useEffect(() => {
    hereRef.current = here;
    markSoonRef.current();
  }, [here]);
};
