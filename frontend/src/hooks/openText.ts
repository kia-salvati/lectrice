import { firstBlockBelow } from '../utils/blocksInView';
import { holdPlace } from '../utils/keepPlace';
import type { PutBack } from '../utils/keepPlace';
import { sectionOf } from '../utils/textSections';
import type { TextSection } from '../utils/textSections';

/** A piece of work on the text ends with the section in which it gets so long. The next sentence, a key or a click waits for no more than one piece. */
const SLICE_MS = 12;
/** Between two pieces. Changing the clip takes several turns of the page's thread, so the voice gets more room while it reads. */
const PAUSE_MS = 4;
const PAUSE_WHILE_LISTENING_MS = 40;
/** What stands so far above and below the window is done together with what is in it, as a share of the window's height. */
const NEAR_VIEW_SHARE = 0.5;
/** Text above the view moves the page when it grows, which ends a scroll that is still going on: it waits so long after the last one. */
const SCROLL_REST_MS = 150;
/** Later frames, too: blocks that come into view give up their estimated height for the real one (`content-visibility`). */
const FRAMES_TO_SETTLE = 3;

export interface TextParts {
  sections: readonly TextSection[];
  /** One for each section, empty until it is built. */
  elements: readonly HTMLElement[];
  /** As wide as a section may be. */
  ruler: HTMLElement;
  /** Puts the text into a section, at once. */
  build: (index: number) => void;
  /** Writes on a section how its text looks: theme and letters. */
  writeLook: (section: HTMLElement) => void;
  /** The voice reads, this book or another one. */
  isListening: () => boolean;
}

export interface OpenText {
  /** This section has just got its text: it takes its look before the browser lays it out. */
  finish: (index: number) => void;
  close: () => void;
}

/** What others may do with the text on the screen. */
interface TextControl {
  change: (change: () => void) => void;
  show: (blockIndex: number) => void;
}

let control: TextControl | null = null;

/** Goes up with every change of the look. */
let look = 1;
/** What stands on each section. When the text is made again, those that stay on the page have it already. */
const writtenOn = new WeakMap<HTMLElement, { look: number; width: number }>();

/**
 * For everything that changes how the text looks or how much room it has. `change` writes it on the page's root. What is in view follows at once
 * and stays at its height, the rest of the book in short pieces of work.
 */
export const changeText = (change: () => void): void => {
  if (control === null) change();
  else control.change(change);
};

/** Somebody goes to this block now, and it may be in a part of the text that isn't built yet. */
export const showBlock = (blockIndex: number): void => control?.show(blockIndex);

/**
 * Builds the text of a book, and later changes it, in short pieces of work from the view outwards. All of a book of 1,000 pages at once keeps
 * WebKit busy for seconds, and the voice is silent when a sentence ends meanwhile. For this each section has the look and the width of the text
 * written on itself: a change on the page's root doesn't reach into it.
 */
export const openText = ({ sections, elements, ruler, build, writeLook, isListening }: TextParts): OpenText => {
  let { width } = ruler.getBoundingClientRect();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let lastScroll = -Infinity;
  /** Where our own scrolling left the page. */
  let leftAt = NaN;
  let putBack: PutBack = () => 0;
  /** Less than a pixel above the text while it is worked on: without it the lines would tremble, because the page scrolls by whole pixels. */
  let gap = 0;

  const isBuilt = (element: HTMLElement) => element.firstChild !== null;
  const isDone = (element: HTMLElement) => {
    const written = writtenOn.get(element);
    return written?.look === look && written.width === width;
  };
  const isAllDone = () => elements.every(isDone);

  const write = (element: HTMLElement) => {
    writeLook(element);
    element.style.width = `${width}px`;
    writtenOn.set(element, { look, width });
  };

  const bring = (index: number) => {
    const element = elements.at(index);
    // A book without any text.
    if (element === undefined) return;
    if (!isBuilt(element)) build(index);
    if (isBuilt(element) && !isDone(element)) write(element);
  };

  const setGap = (px: number) => {
    gap = px;
    ruler.style.height = px === 0 ? '' : `${px}px`;
  };

  /** What the reader looks at is at the same height in the window afterwards, but for less than a pixel. */
  const nearPlace = (work: () => void): number => {
    // One place as long as nobody scrolls, or what is lost by rounding would add up.
    if (window.scrollY !== leftAt) putBack = holdPlace();
    work();
    const rest = putBack();
    leftAt = window.scrollY;
    return rest;
  };
  const inPlace = (work: () => void) => {
    const rest = nearPlace(work);
    if (rest !== 0 && Math.abs(rest) < 1) nearPlace(() => setGap((gap - rest + 1) % 1));
  };

  const indexInView = (): number => {
    const built = elements.filter(isBuilt);
    return Math.max(0, elements.indexOf(built[Math.min(firstBlockBelow(built, 0), built.length - 1)]));
  };

  /** Inside `inPlace`, which knows the place that is put back. */
  const bringView = () => {
    const margin = window.innerHeight * NEAR_VIEW_SHARE;
    const at = indexInView();
    bring(at);
    putBack();
    for (let index = at + 1; index < elements.length && elements[index - 1].getBoundingClientRect().bottom < window.innerHeight + margin; index += 1) bring(index);
    for (let index = at - 1; index >= 0 && elements[index + 1].getBoundingClientRect().top > -margin; index -= 1) {
      bring(index);
      putBack();
    }
  };

  const nearestToDo = (at: number, alsoAbove: boolean): number | null => {
    for (let distance = 0; distance < elements.length; distance += 1) {
      const below = elements[at + distance];
      if (below && !isDone(below)) return at + distance;
      const above = elements[at - distance];
      if (alsoAbove && above && !isDone(above)) return at - distance;
    }
    return null;
  };

  const workOn = () => {
    timer = undefined;
    const started = performance.now();
    const isScrolling = started - lastScroll < SCROLL_REST_MS;
    inPlace(() => {
      const at = indexInView();
      while (performance.now() - started < SLICE_MS) {
        const index = nearestToDo(at, !isScrolling);
        if (index === null) return;
        bring(index);
        // Laid out here and not after the last one, so that its time counts.
        ruler.getBoundingClientRect();
      }
    });
    goOn();
  };
  const goOn = () => {
    if (!isAllDone()) timer ??= setTimeout(workOn, isListening() ? PAUSE_WHILE_LISTENING_MS : PAUSE_MS);
    else if (gap !== 0) nearPlace(() => setGap(0));
  };

  const settle = (framesLeft: number) => requestAnimationFrame(() => {
    if (window.scrollY !== leftAt) return;
    nearPlace(() => {});
    if (framesLeft > 1) settle(framesLeft - 1);
  });

  const change = (apply: () => void) => {
    leftAt = NaN;
    inPlace(() => {
      apply();
      look += 1;
      ({ width } = ruler.getBoundingClientRect());
      bringView();
    });
    settle(FRAMES_TO_SETTLE);
    goOn();
  };

  const show = (blockIndex: number) => {
    const at = sectionOf(sections, blockIndex);
    if (at < 0) return;
    inPlace(() => [at, at + 1, at - 1].filter((index) => index in elements).forEach(bring));
  };

  const handleScroll = () => {
    if (window.scrollY === leftAt) return;
    lastScroll = performance.now();
    if (!isAllDone()) inPlace(bringView);
  };

  const sizes = new ResizeObserver(() => {
    if (ruler.getBoundingClientRect().width !== width) change(() => {});
  });
  sizes.observe(ruler);
  window.addEventListener('scroll', handleScroll, { passive: true });
  goOn();
  const own: TextControl = { change, show };
  control = own;

  return {
    finish: (index) => {
      const element = elements.at(index);
      // The text before this one may have had more sections.
      if (element !== undefined && !isDone(element)) write(element);
    },
    close: () => {
      clearTimeout(timer);
      sizes.disconnect();
      window.removeEventListener('scroll', handleScroll);
      if (control === own) control = null;
    },
  };
};
