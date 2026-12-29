import type { PauseStyle } from './timeLeft.ts';

/** In the order to show. */
export const PAUSE_STYLES: readonly PauseStyle[] = ['short', 'natural', 'long'];
export const PAUSE_STYLE_LABEL: Record<PauseStyle, string> = { short: 'Short', natural: 'Natural', long: 'Long' };

export const knownPauseStyle = (value: unknown): PauseStyle | undefined => PAUSE_STYLES.find((style) => style === value);

export const parsePauses = (stored: string | null): PauseStyle => knownPauseStyle(stored) ?? 'natural';
