import type { ApiErrorName } from './errors';
import type { DocumentSummary, ReadAloud } from './document';
import type { PauseStyle } from '../utils/timeLeft';
import type { Voice } from './voice';

export interface ListResponse<T> { items: T[]; total: number; limit: number; offset: number; }

export interface PageRequest { limit: number; offset: number; }

export interface VoiceList { voices: Voice[]; defaultVoiceId: string; }

export interface ImportResult { document: DocumentSummary; alreadyInLibrary: boolean; }

export type SpeechEngineState = 'ready' | 'failed';

export interface Health { status: 'ok'; speechEngine: SpeechEngineState; }

/** `paused` keeps the finished parts; starting the same export again continues it. */
export type ExportStatus = 'queued' | 'running' | 'paused' | 'done' | 'failed' | 'cancelled';

export type PauseReason = 'user' | 'system' | 'storageFull' | 'engineSwitch';

export interface ExportRange { fromSentence: number; toSentence: number; }

export type ExportLocation = { kind: 'appStorage'; path: string } | { kind: 'shared'; uri: string };

export interface AudioExport {
  id: string;
  documentId: string;
  voiceId: string;
  format: ExportFormat;
  /** The speed baked into the file: 75 to 200, in steps of 5. */
  speedPercent: number;
  engineId: string;
  range: ExportRange | null;
  rangeLabel: string | null;
  /** The book's title when the export started. */
  title: string;
  status: ExportStatus;
  pausedBy: PauseReason | null;
  stage: 'parts' | 'assemble';
  error: ApiErrorName | null;
  sentencesDone: number;
  sentencesTotal: number;
  /** Of the finished parts: the voice couldn't read them. Missing from servers and records older than core 0.6. */
  sentencesLeftOut?: number;
  partsDone: number;
  partsTotal: number;
  estimatedSecondsLeft: number | null;
  fileBytes: number | null;
  /** Set when done: the file's listening length. Missing from servers and records older than core 0.4. */
  durationSeconds?: number | null;
  location: ExportLocation | null;
  waitingForEngine: boolean;
  /** Running, but nothing of it is made at the moment: speech for the listener, or for a phone, has gone first for 10 seconds. */
  waitingForOtherSpeech: boolean;
}

export interface AudioExportResponse { export: AudioExport; }

/** GET /api/documents/{id}/exports, newest first. */
export interface AudioExportList { items: AudioExport[]; }

/** `fit`: 1,440 px on the page's longer side; `zoom`: 2,400 px, to look closer. */
export type PageImageSize = 'fit' | 'zoom';

export type ExportFormat = 'mp3' | 'm4b';

/** An unfinished export of the same file goes on with the pauses it was started with. */
export interface StartExportRequest { voiceId: string; format: ExportFormat; readAloud: ReadAloud; pauses: PauseStyle; }

/** One place where the words stand: the sentence they start in, its PDF page, and the text around them. */
export interface FoundPlace { sentenceId: number; pageIndex: number; before: string; match: string; after: string; }

/**
 * POST /api/documents/{id}/search: up to 100 places from `offset` on, in the order of the book, and how many there are. `notes`: the
 * bookmarks whose note has the words, all of them with the first page and none later; the words around the match are the note's.
 */
export interface SearchResults { total: number; items: FoundPlace[]; notes: FoundPlace[]; }

export interface SearchRequest { query: string; offset: number; }

/** At most one per sentence. A note has up to 1,000 characters and keeps its line breaks. */
export interface Bookmark {
  sentenceId: number;
  createdAt: string;
  /** Not there without a note. */
  note?: string;
  /** When the note was last changed. */
  notedAt?: string;
}
