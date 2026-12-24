import { useLayoutEffect } from 'react';
import type { RefObject } from 'react';
import { bringIntoClear, clearBottom } from '../../hooks/clearView';
import { roomOfStrip } from '../../hooks/reservedRoom';
import { findElement } from '../../hooks/useFollowScroll';

/** Between the sentence and its card. */
const GAP_PX = 8;

/**
 * Keeps the card under its sentence, or above it where the window has no room below. It is a child of the article, so it moves with the
 * text; not of the sentence's block, which clips what leaves it. Measured again when the text or the card changes its size.
 */
export const usePlacedCard = (cardRef: RefObject<HTMLElement | null>, sentenceId: number, blockIndex: number): void => {
  useLayoutEffect(() => {
    const card = cardRef.current;
    const article = card?.closest('article');
    const sentence = findElement(sentenceId, blockIndex);
    if (!card || !article || !sentence) return;

    const stripBottom = roomOfStrip.get();
    const lines = sentence.getBoundingClientRect();
    if (lines.top < stripBottom || lines.bottom > clearBottom()) bringIntoClear(sentence, 'instant');

    let isAbove: boolean | null = null;
    const place = () => {
      const { top, bottom } = sentence.getBoundingClientRect();
      const height = card.offsetHeight;
      // Decided once for each size of the window, so the card doesn't jump over the sentence while someone writes.
      isAbove ??= bottom + GAP_PX + height > clearBottom() && top - GAP_PX - height >= stripBottom;
      card.style.top = `${(isAbove ? top - GAP_PX - height : bottom + GAP_PX) - article.getBoundingClientRect().top}px`;
    };
    /** The whole card, or at least its start. */
    const bringIntoView = () => {
      const { top, bottom } = card.getBoundingClientRect();
      const by = Math.min(Math.max(0, bottom - clearBottom()), top - stripBottom);
      if (by !== 0 && (by > 0 || top < stripBottom)) window.scrollBy({ top: by, behavior: 'instant' });
    };
    const keepUp = () => {
      const { top, bottom } = card.getBoundingClientRect();
      const wasInView = bottom > stripBottom && top < window.innerHeight;
      place();
      // Not where the reader has scrolled away from it.
      if (wasInView) bringIntoView();
    };
    const turn = () => {
      isAbove = null;
      keepUp();
    };

    place();
    bringIntoView();
    const sizes = new ResizeObserver(keepUp);
    sizes.observe(article);
    sizes.observe(card);
    window.addEventListener('resize', turn);
    return () => {
      sizes.disconnect();
      window.removeEventListener('resize', turn);
    };
  }, [cardRef, sentenceId, blockIndex]);
};
