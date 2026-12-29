import type { AudioExport, Bookmark, Health, ImportResult, ListResponse, PageImageSize, PageRequest, SearchRequest, SearchResults, StartExportRequest, VoiceList } from '../types/api';
import type { Correction } from '../types/correction';
import type { DamagedBook, DocumentId, DocumentOverview, DocumentSummary, OpenedDocument, ReadAloud } from '../types/document';
import type { PauseStyle } from '../utils/timeLeft';

export interface SentenceAudioRequest {
  documentId: DocumentId;
  sentenceId: number;
  voiceId: string;
  /** The listener's speed. Audio is always made at 1×; the server uses this to size its read-ahead, and the pause, of which `clipGapMs` takes a larger part the faster it is. */
  rate: number;
  /** What is read besides the text: for the read-ahead, and the pause depends on the next sentence that is read. */
  readAloud: ReadAloud;
  /** The clip ends with the pause before the next sentence. */
  pauses: PauseStyle;
  /** How long this player takes to change to the next clip: the pause is shorter by it. */
  clipGapMs: number;
}

export interface SentenceClip {
  /** audio/wav, made at 1× speed. */
  audio: Blob;
  /** So much of its end is the pause, in ms at 1×. 0 without one, and from a server that adds none. */
  pauseMs: number;
}

export interface VoiceSampleRequest {
  voiceId: string;
  /** A title and three sentences with these pauses, instead of one sentence. */
  pauses?: PauseStyle;
}

/** Both implementations (http and mock) satisfy this. Hooks only see this interface. */
export interface LectriceApi {
  getHealth(signal?: AbortSignal): Promise<Health>;
  listVoices(signal?: AbortSignal): Promise<VoiceList>;
  /** The voice reading a fixed text (audio/wav). Aborting it takes the text out of the server's queue. */
  getVoiceSample(request: VoiceSampleRequest, signal?: AbortSignal): Promise<Blob>;
  listDocuments(page: PageRequest, signal?: AbortSignal): Promise<ListResponse<DocumentSummary>>;
  /** The books with these words in their name or file name, in the order of the list. Aborting it ends the search on the server. The words never stand in an address or a log. */
  findDocuments(query: string, page: PageRequest, signal?: AbortSignal): Promise<ListResponse<DocumentSummary>>;
  /** The books `listDocuments` leaves out because their saved data can't be read. Adding its PDF again repairs one. */
  listDamagedBooks(signal?: AbortSignal): Promise<DamagedBook[]>;
  /** Ends work that was started under this id elsewhere than here (the desktop shell's imports). Answers when nothing is left of it. */
  cancelRequest(requestId: string): Promise<void>;
  /** Aborting it cancels the import; the AbortError comes once nothing is left of it. */
  importPdf(file: File, signal?: AbortSignal): Promise<ImportResult>;
  /** A book an older Lectrice cleaned is cleaned again first, which takes seconds. Aborting that leaves the book as it was. */
  getDocument(id: DocumentId, signal?: AbortSignal): Promise<OpenedDocument>;
  /** Answers at once, also while `getDocument` is cleaning the book again. Counts what is left to hear (`reading`), if nobody has yet. */
  getDocumentSummary(id: DocumentId, signal?: AbortSignal): Promise<DocumentOverview>;
  /** null: the PDF's own name. Answers with the summary, the name as it is kept (one line, hidden characters gone). */
  renameDocument(id: DocumentId, title: string | null): Promise<DocumentSummary>;
  /** `listened`: the sentence was being read aloud; otherwise the reader only moved there. The server keeps the time. */
  saveReadingPosition(id: DocumentId, sentenceId: number, listened: boolean): Promise<void>;
  /** Aborting it ends the search on the server. The words never stand in an address or a log. */
  searchDocument(id: DocumentId, request: SearchRequest, signal?: AbortSignal): Promise<SearchResults>;
  /** In the order of the book. */
  listBookmarks(id: DocumentId, signal?: AbortSignal): Promise<Bookmark[]>;
  /** Marks the sentence, and gives its bookmark the note ('': takes it away). null never touches a note that is there. Answers with the bookmark as it is kept. `outlivesPage`: the browser sends it also when the page goes away. */
  setBookmark(id: DocumentId, sentenceId: number, note: string | null, options?: { outlivesPage: boolean }): Promise<Bookmark>;
  /** Its note goes along. Fine, too, when there is none. */
  deleteBookmark(id: DocumentId, sentenceId: number): Promise<void>;
  /** A figure's picture (image/png or image/jpeg), named by `FigureImage.id`. */
  getDocumentImage(documentId: DocumentId, imageId: string, signal?: AbortSignal): Promise<Blob>;
  /** A page of the original PDF (from 1), drawn when asked. It waits while the server reads another PDF; aborting it ends the drawing. */
  getPageImage(documentId: DocumentId, pageIndex: number, size: PageImageSize, signal?: AbortSignal): Promise<Blob>;
  /** Aborting it takes the sentence out of the server's queue. */
  getSentenceAudio(request: SentenceAudioRequest, signal?: AbortSignal): Promise<SentenceClip>;
  /** The book was left: nothing more of it is made ahead, and an export goes on. The next sentence asked for starts it again. */
  stopReadAhead(documentId: DocumentId): Promise<void>;
  /** "Words from Lectrice", in the order to show. It needs no speech engine. */
  listCorrections(signal?: AbortSignal): Promise<Correction[]>;
  /** For every book, from the next sentence that is asked for. Answers with the entry as it is kept. */
  switchCorrection(id: string, on: boolean): Promise<Correction>;
  startExport(documentId: DocumentId, request: StartExportRequest): Promise<AudioExport>;
  /** This document's exports, newest first, so a running or finished export survives closing the reader. */
  listExports(documentId: DocumentId, signal?: AbortSignal): Promise<AudioExport[]>;
  getExport(exportId: string, signal?: AbortSignal): Promise<AudioExport>;
  /** Keeps the finished parts; only `resumeExport` continues it. */
  pauseExport(exportId: string): Promise<AudioExport>;
  /** Continues a paused export, whatever paused it. */
  resumeExport(exportId: string): Promise<AudioExport>;
  cancelExport(exportId: string): Promise<void>;
  /** A plain URL for an <a download> link, so a large file streams to disk instead of into memory. */
  exportFileUrl(exportId: string): string;
}
