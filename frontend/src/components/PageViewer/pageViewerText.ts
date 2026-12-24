import type { AppError } from '../../api/errors';
import type { AppErrorName } from '../../types/errors';

/** The book was read from this PDF, so what is damaged is Lectrice's own copy, and adding the PDF replaces it. */
const DAMAGED = 'Lectrice’s copy of this PDF is damaged, so its pages can’t be shown. Add the PDF again to repair it.';
const NOT_SAFE = 'This page could not be drawn safely.';

/** Why there is no picture. The text of the page is in the book all the same. */
const REASON: Partial<Record<AppErrorName, string>> = {
  PdfReadFailed: NOT_SAFE,
  PdfTooComplex: NOT_SAFE,
  PdfInvalid: DAMAGED,
  PdfEncrypted: 'The PDF is locked, so its pages can’t be shown.',
  NotEnoughMemory: 'There isn’t enough free memory to show this page.',
  PageNotFound: DAMAGED,
  DocumentNotFound: 'Lectrice has no copy of this PDF any more. Add the PDF again to see its pages.',
  PdfReaderMissing: 'A part of Lectrice is missing, so pages can’t be shown. Reinstall Lectrice.',
};

export const pageProblemText = (error: AppError): string => REASON[error.name] ?? error.message;

/** The same request can't end differently for these: something else has to be done first. */
const LASTING: ReadonlySet<AppErrorName> = new Set(['PdfInvalid', 'PdfEncrypted', 'PageNotFound', 'DocumentNotFound', 'DocumentDamaged', 'PdfReaderMissing']);

export const canTryAgain = (error: AppError): boolean => !LASTING.has(error.name);

export const DRAWING_TEXT = 'Drawing the page…';
/** It may be another book, or missing pictures of this one. */
export const BUSY_TEXT = 'Lectrice is busy reading a PDF. This page comes right after it.';
