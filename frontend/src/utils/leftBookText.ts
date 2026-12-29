import { formatPageMarker } from './pages.ts';

/** After the name of the book that had to give way: "waits at p. 265". */
export const waitsText = (pageLabel: string | null): string => (pageLabel === null ? 'waits' : `waits at ${formatPageMarker(pageLabel)}`);

/** The same with the whole name, for screen readers. */
export const waitsSpokenText = (title: string, pageLabel: string | null): string => `${title} waits${pageLabel === null ? '' : ` at page ${pageLabel}`}`;
