import { useCallback, useEffect, useRef, useState } from 'react';
import { startedInside } from '../utils/events';
import { bringIntoClear, centreInClear, isInClear } from './clearView';
import { showBlock } from './openText';
import { roomOfLookPanel } from './reservedRoom';

/**
 * Smooth scrolling is for the sentence-by-sentence creep. A jump further than this many window heights (a chapter
 * click, a seek) is instant: a long smooth scroll through `content-visibility: auto` blocks drifts off its target as
 * their estimated heights are replaced by real ones along the way.
 */
const SMOOTH_SCROLL_MAX_SCREENS = 2;
/** A smooth scroll is over by then. */
const SMOOTH_SCROLL_MS = 1000;
/** Blocks that come into view give up their estimated height for the real one (`content-visibility`), which moves a place that was looked for. */
const FRAMES_TO_SETTLE = 4;
const SCROLL_KEYS: ReadonlySet<string> = new Set(['PageUp', 'PageDown', 'Home', 'End', 'ArrowUp', 'ArrowDown']);

export interface FollowScroll {
  isFollowing: boolean;
  resumeFollowing: () => void;
  stopFollowing: () => void;
  /** Shows another place than the one that is read, until the reader comes back. */
  lookAt: (sentenceId: number, blockIndex: number | null) => void;
  /** The same for some words in a block. They may stand far from the start of a long one. */
  lookAtWords: (sentenceId: number, blockIndex: number, wordsIn: (block: Element) => Range | undefined) => void;
}

const isFormField = (target: EventTarget | null): boolean => target instanceof Element && target.matches('input, select, textarea');

/** Scrolling or arrowing inside the chapters panels (`data-own-scroll`) moves them, not the text, so it is not "the reader scrolled". */
const isOwnScroll = (event: Event): boolean => startedInside(event, '[data-own-scroll]');

/** Cues and code lines have no element of their own, so the block is the fallback target. */
export const findElement = (sentenceId: number | null, blockIndex: number | null): Element | null => {
  const sentence = sentenceId === null ? null : document.querySelector(`[data-sentence-id="${sentenceId}"]`);
  if (sentence) return sentence;
  return blockIndex === null ? null : document.querySelector(`[data-block-index="${blockIndex}"]`);
};

/** View state: scrolls to the active sentence until the reader scrolls by hand. `isHeld`: the view stays where it is for now (a note is open), and goes on afterwards. */
export const useFollowScroll = (activeSentenceId: number | null, activeBlockIndex: number | null, isHeld = false): FollowScroll => {
  const [isFollowing, setIsFollowing] = useState(true);
  const scrolls = isFollowing && !isHeld;
  const hasScrolledRef = useRef(false);
  const smoothUntilRef = useRef(0);
  /** The next frame in which a place that is looked at is put right. */
  const settlingRef = useRef(0);

  useEffect(() => {
    if (!scrolls) return;
    const element = findElement(activeSentenceId, activeBlockIndex);
    if (!element) return;
    const rect = element.getBoundingClientRect();
    if (!isInClear(rect)) {
      const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      const isNear = Math.abs(rect.top - window.innerHeight / 2) < window.innerHeight * SMOOTH_SCROLL_MAX_SCREENS;
      const isSmooth = hasScrolledRef.current && !reducedMotion && isNear;
      smoothUntilRef.current = isSmooth ? performance.now() + SMOOTH_SCROLL_MS : 0;
      bringIntoClear(element, isSmooth ? 'smooth' : 'instant');
    }
    hasScrolledRef.current = true;
  }, [activeSentenceId, activeBlockIndex, scrolls]);

  // The sentence also leaves the view without a scroll: the window gets another size, text above it takes its real height, or a panel opens over it. It is brought back then.
  useEffect(() => {
    const element = scrolls ? findElement(activeSentenceId, activeBlockIndex) : null;
    const text = element?.closest('article');
    if (!element || !text) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const keepInClear = () => {
      clearTimeout(timer);
      const smoothMsLeft = smoothUntilRef.current - performance.now();
      if (smoothMsLeft > 0) timer = setTimeout(keepInClear, smoothMsLeft);
      else if (!isInClear(element.getBoundingClientRect())) bringIntoClear(element, 'instant');
    };
    const sizes = new ResizeObserver(keepInClear);
    sizes.observe(text);
    window.addEventListener('resize', keepInClear);
    const stopRoom = roomOfLookPanel.subscribe(keepInClear);
    return () => {
      clearTimeout(timer);
      sizes.disconnect();
      stopRoom();
      window.removeEventListener('resize', keepInClear);
    };
  }, [activeSentenceId, activeBlockIndex, scrolls]);

  const stopFollowing = useCallback(() => {
    cancelAnimationFrame(settlingRef.current);
    setIsFollowing(false);
  }, []);

  useEffect(() => {
    const handleScrollGesture = (event: Event) => {
      if (!isOwnScroll(event)) stopFollowing();
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (SCROLL_KEYS.has(event.key) && !isFormField(event.target) && !isOwnScroll(event)) stopFollowing();
    };
    const handlePointerDown = (event: PointerEvent) => {
      if (event.target === document.documentElement) stopFollowing();
    };
    window.addEventListener('wheel', handleScrollGesture, { passive: true });
    window.addEventListener('touchmove', handleScrollGesture, { passive: true });
    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('pointerdown', handlePointerDown);
    return () => {
      cancelAnimationFrame(settlingRef.current);
      window.removeEventListener('wheel', handleScrollGesture);
      window.removeEventListener('touchmove', handleScrollGesture);
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('pointerdown', handlePointerDown);
    };
  }, [stopFollowing]);

  const resumeFollowing = useCallback(() => {
    cancelAnimationFrame(settlingRef.current);
    setIsFollowing(true);
  }, []);

  const look = useCallback((blockIndex: number | null, find: () => Element | Range | null) => {
    stopFollowing();
    if (blockIndex !== null) showBlock(blockIndex);
    const bring = (framesLeft: number) => {
      const rect = find()?.getBoundingClientRect();
      if (rect && !isInClear(rect)) centreInClear(rect);
      settlingRef.current = framesLeft > 0 ? requestAnimationFrame(() => bring(framesLeft - 1)) : 0;
    };
    bring(FRAMES_TO_SETTLE);
  }, [stopFollowing]);

  const lookAt = useCallback((sentenceId: number, blockIndex: number | null) => look(blockIndex, () => findElement(sentenceId, blockIndex)), [look]);

  const lookAtWords = useCallback((sentenceId: number, blockIndex: number, wordsIn: (block: Element) => Range | undefined) => {
    let found: Element | Range | null = null;
    look(blockIndex, () => {
      const block = found === null ? findElement(null, blockIndex) : null;
      found ??= (block && wordsIn(block)) ?? findElement(sentenceId, blockIndex);
      return found;
    });
  }, [look]);

  return { isFollowing, resumeFollowing, stopFollowing, lookAt, lookAtWords };
};
