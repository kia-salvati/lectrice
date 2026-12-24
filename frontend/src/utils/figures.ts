import type { Block, FigureImage } from '../types/document';

const FULL_COLUMN_SHARE = 1;

/** The space a figure takes in the text column, known before its file loads. */
export interface FigureBox { widthPercent: number; aspectRatio: string; }

/** A share outside 0–1 (or a size that isn't a positive number) comes from a broken document: fall back to the full column. */
export const figureBox = ({ width, height, columnShare }: FigureImage): FigureBox => {
  const share = columnShare > 0 && columnShare <= FULL_COLUMN_SHARE ? columnShare : FULL_COLUMN_SHARE;
  const hasSize = width > 0 && height > 0 && Number.isFinite(width) && Number.isFinite(height);
  return { widthPercent: share * 100, aspectRatio: hasSize ? `${width} / ${height}` : 'auto' };
};

/** The text of the caption block right after the block at `blockIndex`, or null. */
export const captionAfter = (blocks: readonly Block[], blockIndex: number): string | null => {
  const next = blocks[blockIndex + 1];
  if (next?.kind !== 'caption') return null;
  return next.text.trim() || null;
};

export const figureAltText = (caption: string | null, pageLabel: string): string => caption ?? `Figure on page ${pageLabel}`;

export const enlargeLabel = (pageLabel: string): string => `Enlarge image, page ${pageLabel}`;

export const missingImageNote = (pageLabel: string): string => `This image couldn’t be shown. It’s on page ${pageLabel} of the PDF.`;
