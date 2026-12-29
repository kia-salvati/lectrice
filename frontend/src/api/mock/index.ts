import type { ImportResult, ListResponse, PageRequest } from '../../types/api';
import type { DocumentOverview, DocumentSummary, OpenedDocument } from '../../types/document';
import type { LectriceApi, SentenceAudioRequest } from '../contract';
import { ClientError } from '../errors';
import { QUIET_IN_CLIPS_MS, QUIET_MS } from '../../utils/timeLeft';
import { listMockCorrections, switchMockCorrection } from './corrections';
import { mockError } from './mockError';
import { cancelMockExport, getMockExport, listMockExports, mockExportFileUrl, pauseMockExport, resumeMockExport, startMockExport } from './exports';
import { findMockImage, makeMockPage } from './images';
import { deleteMockBookmark, listMockBookmarks, searchMockDocument, setMockBookmark } from './places';
import { delay, jitter } from './latency';
import { foldQuery, foldText } from '../../utils/fold';
import { addImported, damagedBooks, documents, fillShelf, findSentenceText, summaries, uncounted, withReading } from './library';
import { isScenarioActive } from './scenario';
import { MOCK_VOICES } from './voices';
import { makeMockWav, mockSpeechSeconds } from './wav';

const AUDIO_ERROR_SENTENCE_ID = 5;
/** About as long as the real sample line. */
const SAMPLE_SECONDS = 3;
const PAUSES_SAMPLE_SECONDS = 9;

/** How long the `slowImport` scenario reads a PDF. */
const SLOW_IMPORT_MS = 60_000;

const MAX_BOOKMARKS = 500;

/** How long a page waits for its turn in the `pageBusy` scenario. */
const PAGE_BUSY_MS = 9_000;

const SHELF_BOOKS = 300;

/** How long the `outdated` scenario takes to clean a book again. */
const RECLEAN_MS = 6_000;

/** Same message, code and HTTP status the backend registry uses (spec §8). */
const ERRORS = {
  TooManyBookmarks: () => mockError('TooManyBookmarks', 'This book has 500 bookmarks, the most Lectrice keeps.', 409),
  StorageFull: () => mockError('StorageFull', "There isn't enough free space.", 507),
  PageNotFound: () => mockError('PageNotFound', 'Page not found.', 404),
  PdfReadFailed: () => mockError('PdfReadFailed', 'This PDF could not be read safely.', 422),
  RequestInvalid: () => mockError('RequestInvalid', 'The request is not valid.', 400),
  PdfNoText: () => mockError('PdfNoText', 'This PDF has no selectable text.', 422),
  DocumentNotFound: () => mockError('DocumentNotFound', 'Document not found.', 404),
  DocumentDamaged: () => mockError('DocumentDamaged', "This book's data is damaged.", 409),
  SentenceNotFound: () => mockError('SentenceNotFound', 'Sentence not found.', 404),
  ImageNotFound: () => mockError('ImageNotFound', 'Image not found.', 404),
  VoiceUnknown: () => mockError('VoiceUnknown', 'Unknown voice.', 400),
  SpeechEngineUnavailable: () => mockError('SpeechEngineUnavailable', "The speech engine isn't available.", 503),
  SpeechSynthesisFailed: () => mockError('SpeechSynthesisFailed', 'Speech generation failed.', 500),
};

/** The core's `clean_name`, near enough: one line, no zero-width characters. */
const cleanMockName = (typed: string): string => typed.replace(/[\u200b-\u200f\u202a-\u202e\u2060-\u206f]/g, '').trim().replace(/\s+/g, ' ');

/** Audio already "generated" once comes back fast, like the backend's cache. */
const generatedAudio = new Set<string>();

const respond = async (ms: number, signal?: AbortSignal): Promise<void> => {
  await delay(ms, signal);
  if (isScenarioActive('offline')) throw new ClientError('NetworkError');
};

if (isScenarioActive('manyBooks')) fillShelf(SHELF_BOOKS);

/** The books that were opened last come first. */
const shelf = (): DocumentSummary[] => (isScenarioActive('empty') ? [] : [...summaries].sort((a, b) => b.lastOpenedAt.localeCompare(a.lastOpenedAt)));
const pageOf = (books: DocumentSummary[], { limit, offset }: PageRequest): ListResponse<DocumentSummary> => ({ items: books.slice(offset, offset + limit).map(withReading), total: books.length, limit, offset });

export const mockApi: LectriceApi = {
  async getHealth(signal) {
    await respond(jitter(80, 60), signal);
    return { status: 'ok', speechEngine: isScenarioActive('engineFailed') ? 'failed' : 'ready' };
  },

  async listVoices(signal) {
    await respond(jitter(120, 80), signal);
    return MOCK_VOICES;
  },

  async getVoiceSample({ voiceId, pauses }, signal) {
    await respond(jitter(400, 300), signal);
    if (isScenarioActive('engineFailed')) throw ERRORS.SpeechEngineUnavailable();
    if (!MOCK_VOICES.voices.some((voice) => voice.id === voiceId)) throw ERRORS.VoiceUnknown();
    return makeMockWav(pauses === undefined ? SAMPLE_SECONDS : PAUSES_SAMPLE_SECONDS);
  },

  async listDocuments(page: PageRequest, signal): Promise<ListResponse<DocumentSummary>> {
    await respond(jitter(200, 150), signal);
    return pageOf(shelf(), page);
  },

  async findDocuments(query, page, signal) {
    await respond(jitter(80, 80), signal);
    const words = foldQuery(query);
    return pageOf(shelf().filter(({ title, sourceFileName }) => [title, sourceFileName].some((name) => foldText(name).text.includes(words))), page);
  },

  async listDamagedBooks(signal) {
    await respond(jitter(60, 60), signal);
    return isScenarioActive('damaged') ? [...damagedBooks] : [];
  },

  async cancelRequest() {
    await respond(jitter(20, 20));
  },

  async importPdf(file: File, signal): Promise<ImportResult> {
    await respond(isScenarioActive('slowImport') ? SLOW_IMPORT_MS : jitter(1600, 800), signal);
    if (isScenarioActive('noText')) throw ERRORS.PdfNoText();
    const { summary, alreadyInLibrary } = addImported(file);
    return { document: withReading(summary), alreadyInLibrary };
  },

  async getDocument(id, signal): Promise<OpenedDocument> {
    await respond(isScenarioActive('outdated') ? RECLEAN_MS : jitter(300, 200), signal);
    if (isScenarioActive('damaged')) throw ERRORS.DocumentDamaged();
    const document = documents.get(id);
    if (!document) throw ERRORS.DocumentNotFound();
    const summary = summaries.find((item) => item.id === id);
    if (summary) summary.lastOpenedAt = new Date().toISOString();
    return { ...document, lastSentenceId: summary?.lastSentenceId ?? document.lastSentenceId, listenedAt: summary?.listenedAt ?? document.listenedAt };
  },

  async getDocumentSummary(id, signal): Promise<DocumentOverview> {
    await respond(jitter(40, 40), signal);
    const summary = summaries.find((item) => item.id === id);
    if (!summary) throw ERRORS.DocumentNotFound();
    uncounted.delete(id);
    return { ...withReading(summary), isOutdated: isScenarioActive('outdated') };
  },

  async renameDocument(id, title) {
    await respond(jitter(150, 100));
    const summary = summaries.find((item) => item.id === id);
    if (!summary) throw ERRORS.DocumentNotFound();
    const name = title === null ? summary.pdfTitle : cleanMockName(title);
    if (name === '') throw ERRORS.RequestInvalid();
    summary.title = name;
    const document = documents.get(id);
    if (document) documents.set(id, { ...document, title: name });
    return withReading(summary);
  },

  async saveReadingPosition(id, sentenceId, listened) {
    await respond(jitter(60, 60));
    const summary = summaries.find((item) => item.id === id);
    if (!summary) throw ERRORS.DocumentNotFound();
    summary.lastSentenceId = sentenceId;
    summary.listenedAt = listened ? new Date().toISOString() : null;
  },

  async searchDocument(id, request, signal) {
    await respond(jitter(60, 80), signal);
    const document = documents.get(id);
    if (!document) throw ERRORS.DocumentNotFound();
    return searchMockDocument(document, request);
  },

  async listBookmarks(id, signal) {
    await respond(jitter(40, 40), signal);
    return listMockBookmarks(id);
  },

  async setBookmark(id, sentenceId, note) {
    await respond(jitter(60, 60));
    if (isScenarioActive('diskFull')) throw ERRORS.StorageFull();
    const kept = listMockBookmarks(id);
    if (kept.length >= MAX_BOOKMARKS && !kept.some((bookmark) => bookmark.sentenceId === sentenceId)) throw ERRORS.TooManyBookmarks();
    return setMockBookmark(id, sentenceId, note);
  },

  async deleteBookmark(id, sentenceId) {
    await respond(jitter(60, 60));
    deleteMockBookmark(id, sentenceId);
  },

  async getDocumentImage(documentId, imageId, signal) {
    await respond(jitter(300, 500), signal);
    if (!documents.has(documentId)) throw ERRORS.DocumentNotFound();
    const image = findMockImage(imageId);
    if (image === null) throw ERRORS.ImageNotFound();
    return image;
  },

  async getPageImage(documentId, pageIndex, _size, signal) {
    await respond(isScenarioActive('pageBusy') ? PAGE_BUSY_MS : jitter(400, 500), signal);
    const document = documents.get(documentId);
    if (!document) throw ERRORS.DocumentNotFound();
    if (pageIndex < 1 || pageIndex > document.pageCount) throw ERRORS.PageNotFound();
    if (isScenarioActive('pageFailed')) throw ERRORS.PdfReadFailed();
    return makeMockPage(document, pageIndex);
  },

  async stopReadAhead() {},

  async getSentenceAudio({ documentId, sentenceId, voiceId, rate, pauses, clipGapMs }: SentenceAudioRequest, signal) {
    const key = `${documentId}/${voiceId}/${sentenceId}`;
    await respond(generatedAudio.has(key) ? jitter(20, 30) : jitter(500, 700), signal);
    if (isScenarioActive('engineFailed')) throw ERRORS.SpeechEngineUnavailable();
    if (isScenarioActive('audioError') && sentenceId === AUDIO_ERROR_SENTENCE_ID) throw ERRORS.SpeechSynthesisFailed();
    if (!MOCK_VOICES.voices.some((voice) => voice.id === voiceId)) throw ERRORS.VoiceUnknown();
    const text = findSentenceText(documentId, sentenceId);
    if (text === null) throw ERRORS.SentenceNotFound();
    generatedAudio.add(key);
    // Near enough: as if the next sentence were in the same paragraph.
    const pauseMs = Math.max(0, QUIET_MS[pauses].sentence - QUIET_IN_CLIPS_MS - clipGapMs * rate);
    return { audio: makeMockWav(mockSpeechSeconds(text) + pauseMs / 1000), pauseMs };
  },

  async listCorrections(signal) {
    await respond(jitter(60, 60), signal);
    return listMockCorrections();
  },

  async switchCorrection(id, on) {
    await respond(jitter(60, 60));
    return switchMockCorrection(id, on);
  },

  async startExport(documentId, request) {
    await respond(jitter(150, 100));
    return startMockExport(documentId, request);
  },

  async listExports(documentId, signal) {
    await respond(jitter(80, 60), signal);
    if (!documents.has(documentId)) throw ERRORS.DocumentNotFound();
    return listMockExports(documentId);
  },

  async getExport(exportId, signal) {
    await respond(jitter(80, 60), signal);
    return getMockExport(exportId);
  },

  async pauseExport(exportId) {
    await respond(jitter(80, 60));
    return pauseMockExport(exportId);
  },

  async resumeExport(exportId) {
    await respond(jitter(80, 60));
    return resumeMockExport(exportId);
  },

  async cancelExport(exportId) {
    await respond(jitter(80, 60));
    cancelMockExport(exportId);
  },

  exportFileUrl: () => mockExportFileUrl(),
};
