import { useEffect } from 'react';
import type { RefObject } from 'react';
import { blocksBetween } from '../../utils/blocksInView';
import { foundPlaces } from '../../utils/foundPlaces';

/** `::highlight(found)` in the article's stylesheet. */
const HIGHLIGHT_NAME = 'found';
/** Marked above and below the window, too, as a share of its height. */
const NEAR_VIEW_SHARE = 0.5;
/** Then a key press or a click gets its turn. */
const SLICE_MS = 8;

/** Page numbers, buttons and labels stand between the text but aren't part of it. */
const isBookText = (node: Node): boolean => node.parentElement?.closest('button, [data-aside]') === null;

const textNodesOf = (block: Element): Text[] => {
  const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT, (node) => (isBookText(node) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT));
  const nodes: Text[] = [];
  while (walker.nextNode()) nodes.push(walker.currentNode as Text);
  return nodes;
};

/** The words in one block, also where they run from one sentence into the next. */
const rangesIn = (block: Element, foldedQuery: string): Range[] => {
  const nodes = textNodesOf(block);
  return foundPlaces(nodes.map((node) => node.data), foldedQuery).map(({ first, last }) => {
    const range = document.createRange();
    range.setStart(nodes[first.piece], first.offset);
    range.setEnd(nodes[last.piece], last.offset + 1);
    return range;
  });
};

/**
 * Underlines the words that were found in the blocks near the view. The browser draws the marks over the text (CSS Custom
 * Highlight), so nothing in the page changes. A web view that can't do that shows the list only. It works in short slices:
 * what is typed or pressed next never waits for it.
 */
export const useFoundMarks = (articleRef: RefObject<HTMLElement | null>, foldedQuery: string): void => {
  useEffect(() => {
    const article = articleRef.current;
    if (foldedQuery === '' || !article || !('highlights' in CSS)) return;
    const blocks = Array.from(article.querySelectorAll('[data-block-index]'));
    const rangesOf = new Map<Element, Range[]>();
    const marks = new Highlight();
    CSS.highlights.set(HIGHLIGHT_NAME, marks);
    let timer: ReturnType<typeof setTimeout> | undefined;

    const markNearView = () => {
      timer = undefined;
      const margin = window.innerHeight * NEAR_VIEW_SHARE;
      const near = blocks.slice(...blocksBetween(blocks, -margin, window.innerHeight + margin));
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
          return;
        }
        const ranges = rangesIn(block, foldedQuery);
        rangesOf.set(block, ranges);
        ranges.forEach((range) => marks.add(range));
      }
    };
    const markSoon = () => { timer ??= setTimeout(markNearView); };

    // The article's height changes with the text size and the window's width, which bring other blocks near without a scroll.
    const sizes = new ResizeObserver(markSoon);
    sizes.observe(article);
    window.addEventListener('scroll', markSoon, { passive: true });
    return () => {
      clearTimeout(timer);
      sizes.disconnect();
      window.removeEventListener('scroll', markSoon);
      CSS.highlights.delete(HIGHLIGHT_NAME);
    };
  }, [articleRef, foldedQuery]);
};
