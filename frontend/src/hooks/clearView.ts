import { lineHeightOf } from '../utils/pageLook';
import { roomOfLookPanel, roomOfSheet, roomOfStrip } from './reservedRoom';
import { pageShape, textSizeSetting } from './settings';

/** Keeps what is looked at clear of the fixed pill at the bottom. */
const BOTTOM_CLEARANCE_PX = 120;
/** Share of the window height above which the active sentence counts as scrolled out of view. */
const TOP_CLEARANCE_SHARE = 0.15;
/** In a low window that share is less than the strip at the top: a line of text stays free below the strip, or below the folded sheet. */
const lineOfText = (): number => textSizeSetting.get() * lineHeightOf(pageShape());

/** Below the panel for the look of the page there are few lines, and none is to spare. */
const BELOW_PANEL_PX = 8;

const clearTop = (): number => Math.max(window.innerHeight * TOP_CLEARANCE_SHARE, Math.max(roomOfStrip.get(), roomOfSheet.get()) + lineOfText(), roomOfLookPanel.get() + BELOW_PANEL_PX);
export const clearBottom = (): number => window.innerHeight - BOTTOM_CLEARANCE_PX;

/** In the clear part of the window: not above it, and not behind the pill. */
export const isInClear = ({ top, bottom }: DOMRect): boolean => top >= clearTop() && bottom <= clearBottom();

/** Its block is too far away to be laid out (`content-visibility`). Where it stands is a guess then, outside of its block, and a way measured by that ends beside it. */
const isPlaceGuessed = (element: Element): boolean => element.checkVisibility?.({ contentVisibilityAuto: true }) === false;

const showStart = (element: Element, behavior: ScrollBehavior): void => {
  const isGuessed = isPlaceGuessed(element);
  // Only a scroll to the element itself has its block laid out.
  if (isGuessed) element.scrollIntoView({ block: 'start', behavior: 'instant' });
  window.scrollBy({ top: element.getBoundingClientRect().top - clearTop(), behavior: isGuessed ? 'instant' : behavior });
};

/** In the middle. One that is higher than the clear part shows its start, and so does each below the panel for the look of the page: with larger letters it grows downwards. */
export const bringIntoClear = (element: Element, behavior: ScrollBehavior): void => {
  const { height } = element.getBoundingClientRect();
  if (height <= clearBottom() - clearTop() && roomOfLookPanel.get() === 0) element.scrollIntoView({ block: 'center', behavior });
  else showStart(element, behavior);
};

/** The middle between the strip (or the folded sheet) and the pill, for a part of the text that is no element. At once. */
export const centreInClear = ({ top, bottom }: DOMRect): void => window.scrollBy({ top: (top + bottom - clearTop() - clearBottom()) / 2, behavior: 'instant' });
