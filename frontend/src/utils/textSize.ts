/** Sizes of the reading text in px at the browser's usual 16 px. The first five are the phone's; the last is twice the default. */
export const TEXT_SIZES: readonly { px: number; name: string }[] = [
  { px: 15, name: 'Small' },
  { px: 17, name: 'Medium' },
  { px: 19, name: 'Large' },
  { px: 22, name: 'Larger' },
  { px: 26, name: 'Very large' },
  { px: 32, name: 'Huge' },
  { px: 38, name: 'Giant' },
];
export const DEFAULT_TEXT_SIZE = 19;

const SMALLEST = TEXT_SIZES[0].px;
const LARGEST = TEXT_SIZES[TEXT_SIZES.length - 1].px;

/** The nearest size there is; between two, the larger one. */
export const toTextSize = (px: number): number => TEXT_SIZES.reduce((best, { px: size }) => (Math.abs(size - px) <= Math.abs(best - px) ? size : best), SMALLEST);

const WHOLE_PX = /^[1-9]\d{0,2}$/;

export const parseTextSize = (stored: string | null): number => (stored !== null && WHOLE_PX.test(stored) ? toTextSize(Number(stored)) : DEFAULT_TEXT_SIZE);

const indexOf = (px: number): number => TEXT_SIZES.findIndex((size) => size.px === px);

export const smallerText = (px: number): number => TEXT_SIZES[Math.max(0, indexOf(px) - 1)].px;
export const largerText = (px: number): number => TEXT_SIZES[Math.min(TEXT_SIZES.length - 1, indexOf(px) + 1)].px;
export const isSmallestText = (px: number): boolean => px === SMALLEST;
export const isLargestText = (px: number): boolean => px === LARGEST;
export const textSizeName = (px: number): string => TEXT_SIZES[indexOf(px)].name;

const USUAL_ROOT_PX = 16;

/** In rem, so a reader who set larger letters in the browser keeps them. */
export const textSizeCss = (px: number): string => `${px / USUAL_ROOT_PX}rem`;
