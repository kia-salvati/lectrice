import { msLeftOfClip } from '../hooks/useAudioElement';
import { isSomebodyListening } from './playerStore';

/** What WebKitGTK 2.50 needs for one section of an open book (`openText.ts`) when it lays out the whole text in one piece, on a busy laptop. */
const MS_FOR_A_SECTION = 20;
const LOOK_EVERY_MS = 50;

/**
 * For the few things after which WebKit lays out all of an open book in one piece, up to four seconds in one of 1,000 pages: new fonts, and
 * another theme of the window. The next clip can't be put in meanwhile. So it is done at once while nobody listens or the book is short, else
 * while a sentence is heard that goes on long enough. After `longestWaitMs` the beginning of any sentence will do. Answers how to call it off.
 */
export const whenVoiceHasRoom = (work: () => void, longestWaitMs = Infinity): (() => void) => {
  const started = performance.now();
  let leftBefore = 0;
  const hasRoom = () => {
    if (!isSomebodyListening()) return true;
    const left = msLeftOfClip();
    const isNewClip = left > leftBefore;
    leftBefore = left;
    return left >= document.querySelectorAll('[data-text-section]').length * MS_FOR_A_SECTION || (isNewClip && performance.now() - started > longestWaitMs);
  };
  if (hasRoom()) {
    work();
    return () => {};
  }
  const timer = setInterval(() => {
    if (!hasRoom()) return;
    clearInterval(timer);
    work();
  }, LOOK_EVERY_MS);
  return () => clearInterval(timer);
};
