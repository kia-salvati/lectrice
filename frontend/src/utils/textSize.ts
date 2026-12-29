/** Sizes of the reading text in px at the browser's usual 16 px. The first five are the phone's; the last is twice the default. */
export const TEXT_SIZES: readonly number[] = [15, 17, 19, 22, 26, 32, 38];
export const DEFAULT_TEXT_SIZE = 19;

const SMALLEST = TEXT_SIZES[0];
const LARGEST = TEXT_SIZES[TEXT_SIZES.length - 1];

/** The nearest size there is; between two, the larger one. */
export const toTextSize = (px: number): number => TEXT_SIZES.reduce((best, size) => (Math.abs(size - px) <= Math.abs(best - px) ? size : best), SMALLEST);

const WHOLE_PX = /^[1-9]\d{0,2}$/;

export const parseTextSize = (stored: string | null): number => (stored !== null && WHOLE_PX.test(stored) ? toTextSize(Number(stored)) : DEFAULT_TEXT_SIZE);

export const smallerText = (px: number): number => TEXT_SIZES[Math.max(0, TEXT_SIZES.indexOf(px) - 1)];
export const largerText = (px: number): number => TEXT_SIZES[Math.min(TEXT_SIZES.length - 1, TEXT_SIZES.indexOf(px) + 1)];
export const isSmallestText = (px: number): boolean => px === SMALLEST;
export const isLargestText = (px: number): boolean => px === LARGEST;
/** Of the usual size, as it is shown. */
export const textSizePercent = (px: number): number => Math.round((px / DEFAULT_TEXT_SIZE) * 100);
export const textSizeText = (px: number): string => `${textSizePercent(px)} %`;

const USUAL_ROOT_PX = 16;

/** In rem, so a reader who set larger letters in the browser keeps them. */
export const textSizeCss = (px: number): string => `${px / USUAL_ROOT_PX}rem`;
