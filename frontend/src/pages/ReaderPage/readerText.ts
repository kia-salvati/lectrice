import type { TocEntry } from '../../types/document';
import { formatCount } from '../../utils/numbers';
import { formatPageMarker, formatPdfPage } from '../../utils/pages';
import { secondsBetween } from '../../utils/playbackOrder';
import type { PlaybackOrder } from '../../utils/playbackOrder';
import { playerStatusParts } from '../../utils/playerStatus';
import type { PlayerState, StatusPart } from '../../utils/playerStatus';
import { formatTimeLeft } from '../../utils/time';
import type { Pace } from '../../utils/timeLeft';
import { chapterLabel, entryEndSentenceId, formatChapterPercent, percentThrough } from '../../utils/toc';
import type { TocLocation } from '../../utils/toc';

interface StatusInput {
  state: PlayerState;
  /** The shell's own words for a missing voice; they replace "The voice stopped". */
  voiceStatus: string | null;
  pageLabel: string;
  lastPageLabel: string;
  chapterTitle: string | null;
  speedPercent: number;
  /** Shortened. */
  bookTitle: string;
}

/** The pill's status parts. */
export const statusParts = ({ state, voiceStatus, pageLabel, lastPageLabel, chapterTitle, speedPercent, bookTitle }: StatusInput): StatusPart[] => (state === 'engineFailed' && voiceStatus !== null
  ? [{ text: voiceStatus, shrinks: true }]
  : playerStatusParts(state, { pageText: formatPageMarker(pageLabel), lastPageText: lastPageLabel, chapter: chapterTitle === null ? null : chapterLabel(chapterTitle) }, speedPercent, bookTitle));

/** "Sentence 120 of 7,939, page 37": what the progress slider says. */
export const positionText = (position: number, playableCount: number, pageLabel: string): string => `Sentence ${formatCount(position + 1)} of ${formatCount(playableCount)}, page ${pageLabel}`;

/** "Page 37 · PDF page 61 of 429" */
export const locationText = (pageLabel: string, pageIndex: number | null, pageCount: number): string => `Page ${pageLabel} · ${pageIndex === null ? '' : formatPdfPage(pageIndex)} of ${formatCount(pageCount)}`;

export interface ChapterLineText { pathText: string; progressText: string; }

interface ChapterLineInput {
  toc: readonly TocEntry[];
  location: TocLocation;
  sentenceId: number;
  sentenceCount: number;
  order: PlaybackOrder;
  pace: Pace;
  /** The book was read to its end: nothing is left of its last chapter. */
  isFinished: boolean;
}

/** The popover's chapter line: "7. Long Documents › 7.3 Tables" and "38 % of this chapter · 9 min left in it". */
export const chapterLine = ({ toc, location, sentenceId, sentenceCount, order, pace, isFinished }: ChapterLineInput): ChapterLineText => {
  const chapterTitle = toc[location.chapterIndex].title;
  const pathText = location.sectionIndex === null ? chapterTitle : `${chapterTitle} › ${toc[location.sectionIndex].title}`;
  const percentText = formatChapterPercent(percentThrough(toc, location.chapterIndex, sentenceId, sentenceCount));
  if (isFinished) return { pathText, progressText: percentText };
  const secondsLeftInChapter = secondsBetween(order, sentenceId, entryEndSentenceId(toc, location.chapterIndex), pace);
  return { pathText, progressText: `${percentText} · ${formatTimeLeft(secondsLeftInChapter)} in it` };
};
