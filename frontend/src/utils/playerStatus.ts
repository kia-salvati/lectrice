import { DEFAULT_SPEED_PERCENT, formatSpeed } from './speed.ts';
import type { ChapterLabel } from './toc';

export type PlaybackStatus = 'paused' | 'preparing' | 'playing' | 'ended';

/** `unreachable` means /health itself failed. */
export type EngineState = 'checking' | 'ready' | 'failed' | 'unreachable';

export type PlayerState = 'engineFailed' | 'preparing' | 'playing' | 'paused' | 'ended';

/** One span of the pill's status. Only a part that `shrinks` gets the ellipsis; the others keep their width. */
export interface StatusPart { text: string; shrinks: boolean; }

/** Where the reader is: "p. 37" / "p. 37 of 412" and the chapter, when the book has one here. */
export interface StatusLocation { pageText: string; lastPageText: string; chapter: ChapterLabel | null; }

/** In the pill of the book and in the small player. */
export const VOICE_STOPPED = 'The voice stopped';
/** There, too, and where a voice sample is made. */
export const PREPARING_AUDIO = 'Preparing audio…';

const ENGINE_BLOCKS_PLAYBACK: Record<EngineState, boolean> = { checking: false, ready: false, failed: true, unreachable: true };

export const playerState = (engine: EngineState, status: PlaybackStatus): PlayerState => (ENGINE_BLOCKS_PLAYBACK[engine] ? 'engineFailed' : status);

/** "Ch. 7" */
const formatChapterNumber = (number: string): string => `Ch. ${number}`;

const fixed = (text: string): StatusPart => ({ text, shrinks: false });
const shrinking = (text: string): StatusPart => ({ text, shrinks: true });

const speedPart = (speedPercent: number): StatusPart[] => (speedPercent === DEFAULT_SPEED_PERCENT ? [] : [fixed(formatSpeed(speedPercent))]);

/** "Ch. 7 · Long Documents · p. 213" with a chapter, else today's "p. 37 of 412" as one span. */
const locationParts = ({ pageText, lastPageText, chapter }: StatusLocation): StatusPart[] => {
  if (chapter === null) return [shrinking(`${pageText} of ${lastPageText}`)];
  const number = chapter.number === null ? [] : [fixed(formatChapterNumber(chapter.number))];
  return [...number, shrinking(chapter.name), fixed(pageText)];
};

const STATUS_PARTS: Record<PlayerState, (location: StatusLocation, speedPercent: number, bookTitle: string) => StatusPart[]> = {
  engineFailed: () => [shrinking(VOICE_STOPPED)],
  preparing: () => [shrinking(PREPARING_AUDIO)],
  playing: (location, speedPercent) => [...locationParts(location), ...speedPart(speedPercent)],
  paused: (location) => [fixed('Paused'), ...locationParts(location)],
  ended: (_location, _speedPercent, bookTitle) => [fixed('Finished'), shrinking(bookTitle)],
};

/** The pill's short status, as parts joined by " · ". */
export const playerStatusParts = (state: PlayerState, location: StatusLocation, speedPercent: number, bookTitle: string): StatusPart[] => STATUS_PARTS[state](location, speedPercent, bookTitle);
