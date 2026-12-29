import { formatCount } from './numbers.ts';

/** The core finds no more than one more than this, which means "and more". */
export const MOST_COUNTED = 9_999;

/** "9,999+" where the core stopped counting. */
export const countText = (total: number): string => (total > MOST_COUNTED ? `${formatCount(MOST_COUNTED)}+` : formatCount(total));

/** "2 of 12". `index` counts from 0. */
export const placeNumberText = (index: number, total: number): string => `${formatCount(index + 1)} of ${countText(total)}`;
