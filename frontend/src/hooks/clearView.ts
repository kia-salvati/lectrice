import { roomOfStrip } from './reservedRoom';
import { textSizeSetting } from './settings';

/** Keeps what is looked at clear of the fixed pill at the bottom. */
const BOTTOM_CLEARANCE_PX = 120;
/** Share of the window height above which the active sentence counts as scrolled out of view. */
const TOP_CLEARANCE_SHARE = 0.15;
/** In a low window that share is less than the strip at the top: a line of text, in its letter size, stays free below the strip. */
const LINE_HEIGHT = 1.7;

const clearTop = (): number => Math.max(window.innerHeight * TOP_CLEARANCE_SHARE, roomOfStrip.get() + textSizeSetting.get() * LINE_HEIGHT);
export const clearBottom = (): number => window.innerHeight - BOTTOM_CLEARANCE_PX;

/** In the clear part of the window: not above it, and not behind the pill. */
export const isInClear = ({ top, bottom }: DOMRect): boolean => top >= clearTop() && bottom <= clearBottom();

/** In the middle; one that is higher than the clear part shows its start. */
export const bringIntoClear = (element: Element, behavior: ScrollBehavior): void => {
  const { height, top } = element.getBoundingClientRect();
  if (height <= clearBottom() - clearTop()) element.scrollIntoView({ block: 'center', behavior });
  else window.scrollBy({ top: top - clearTop(), behavior });
};
