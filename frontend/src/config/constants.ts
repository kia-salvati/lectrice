import { platform } from '../platform';
import type { ExportFormat } from '../types/api';

/** Mirrors the backend's upload.max_mb. The server re-checks. */
export const MAX_UPLOAD_MB = 200;
export const MAX_UPLOAD_BYTES = MAX_UPLOAD_MB * 1024 * 1024;

/** Sentences fetched ahead of the one playing. */
export const PREFETCH_AHEAD = 2;

/** A place is saved as soon as the reader is there, but not more often than this. */
export const POSITION_SAVE_INTERVAL_MS = 500;

export const RECENT_PAGE_SIZE = 20;
/** PDFs taken from one drop or one file dialog. */
export const MAX_FILES_AT_ONCE = 50;
/** The largest page the server gives (`ListOptions::MAX_LIMIT`). */
export const MAX_PAGE_SIZE = 100;

export const EXPORT_FORMATS: readonly ExportFormat[] = platform.exportFormats;

export const EXPORT_FORMAT_LABEL: Record<ExportFormat, string> = { mp3: 'MP3', m4b: 'M4B (audiobook)' };

/** File extension per format, for the download name. */
export const EXPORT_FORMAT_EXTENSION: Record<ExportFormat, string> = { mp3: 'mp3', m4b: 'm4b' };

export const EXPORT_POLL_INTERVAL_MS = 1000;
/** The longest wait between two looks at an export after its polls failed. */
export const EXPORT_POLL_MAX_MS = 30_000;

/** The chapters rail needs this much width beside the text column; below it the bottom sheet is used. */
export const WIDE_SCREEN_QUERY = '(min-width: 1200px)';
/** Phone layout: the chapters sheet becomes a full-width modal. */
export const NARROW_SCREEN_QUERY = '(max-width: 720px)';
export const DARK_QUERY = '(prefers-color-scheme: dark)';
/** A device without a mouse, and most likely without a keyboard. */
export const TOUCH_ONLY_QUERY = '(hover: none) and (pointer: coarse)';

/** Whether the reader closed the chapters rail; remembered across books. */
export const RAIL_OPEN_STORAGE_KEY = 'lectrice.chaptersRailOpen';

/** How long the OS's file-dialog close animation gets before the screen under it changes (KWin's Scale effect ≈ 0.2 s). */
export const FILE_DIALOG_SETTLE_MS = 250;
/** The wait ends by then even if the window never reports focus again. */
export const FILE_DIALOG_SETTLE_MAX_MS = 1000;

/** How long a message that only tells something stays. */
export const MESSAGE_MS = 8000;
