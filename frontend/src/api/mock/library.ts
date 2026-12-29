import type { DamagedBook, DocumentSummary, OpenedDocument, ReadAloud, ReadingProgress, Sentence } from '../../types/document';
import { isSkippedBlock } from '../../utils/blocks';
import { buildPlaybackOrder } from '../../utils/playbackOrder';
import { NO_LENGTH, countChars, pauseBetween, withSentence } from '../../utils/timeLeft';
import { buildChapteredBody, buildDocument, lastPage } from './buildDocument';
import { CHAPTER, FIRST_ARABIC_PAGE, LONG_BOOK_CHAPTERS, LONG_BOOK_SUBSECTIONS, PREFACE } from './sampleText';

const LONG_BOOK_BODY_REPEATS = 2;
const LONG_BOOK_RESUME_SECTION = '7.3 ';
const LONG_BOOK_RESUME_OFFSET = 4;
const HOUR_MS = 3_600_000;
const DAY_MS = 24 * HOUR_MS;

const hoursAgo = (hours: number): string => new Date(Date.now() - hours * HOUR_MS).toISOString();

/** Every stored sentence, including skipped blocks' sentences and cues (ids are sequential over all of them). */
const allSentences = (document: OpenedDocument): Sentence[] => document.blocks.flatMap((block) => ('cue' in block && block.cue ? [block.cue, ...block.sentences] : block.sentences));

const countSentences = (document: OpenedDocument): number => allSentences(document).length;

const EVERY_READ_ALOUD: readonly ReadAloud[] = [false, true].flatMap((skippedBlocks) => [false, true].map((footnotes) => ({ skippedBlocks, footnotes })));
/** As in the core: nothing more is read after the place, with switches of "read aloud" that lead there. */
const isFinishedAt = (book: Pick<OpenedDocument, 'blocks'>, place: number): boolean =>
  EVERY_READ_ALOUD.some((readAloud) => buildPlaybackOrder(book, readAloud).sentenceIds.at(-1) === place);

/** The core's count of what is left, near enough: the pauses are those of a book whose text alone is read. */
const countLeft = ({ blocks }: Pick<OpenedDocument, 'blocks'>, lastSentenceId: number | null): ReadingProgress => {
  const left: ReadingProgress['left'] = { text: NO_LENGTH, cues: NO_LENGTH, skipped: NO_LENGTH, footnotes: NO_LENGTH };
  blocks.forEach((block, at) => {
    const next = blocks.find(({ kind }, index) => index > at && kind !== 'caption' && kind !== 'figure' && kind !== 'footnote');
    const count = (part: keyof ReadingProgress['left'], sentences: readonly Sentence[]) => sentences.forEach(({ id, text, speechText }, index) => {
      if (id < (lastSentenceId ?? 0)) return;
      const isLast = index === sentences.length - 1;
      left[part] = withSentence(left[part], countChars(speechText ?? text), !isLast ? 'sentence' : next === undefined ? null : pauseBetween(block, next));
    });
    if ('cue' in block && block.cue) count('cues', [block.cue]);
    count(block.kind === 'footnote' ? 'footnotes' : isSkippedBlock(block) ? 'skipped' : 'text', block.sentences);
  });
  return { isFinished: lastSentenceId !== null && isFinishedAt({ blocks }, lastSentenceId), left };
};

/** Its numbers with the place it stands at now. */
export const withReading = (summary: DocumentSummary): DocumentSummary => {
  const document = documents.get(summary.id);
  return { ...summary, reading: document && !uncounted.has(summary.id) ? countLeft(document, summary.lastSentenceId) : null };
};

const summarize = (document: OpenedDocument, addedAt: string, lastOpenedAt: string): DocumentSummary => ({
  id: document.id,
  title: document.title,
  pdfTitle: document.title,
  sourceFileName: document.sourceFileName,
  pageCount: document.pageCount,
  sentenceCount: countSentences(document),
  cleanerVersion: document.cleanerVersion,
  addedAt,
  lastOpenedAt,
  listenedAt: document.listenedAt,
  lastSentenceId: document.lastSentenceId,
  reading: countLeft(document, document.lastSentenceId),
});

const calm = buildDocument({ id: 'mock-calm', title: 'Designing Calm Software', sourceFileName: 'designing-calm-software.pdf', pageCount: 18, firstArabicPage: FIRST_ARABIC_PAGE, lastSentenceId: 23 }, [...PREFACE, ...CHAPTER]);

const longBookBlocks = [...PREFACE, ...buildChapteredBody(CHAPTER.slice(1), LONG_BOOK_CHAPTERS, LONG_BOOK_SUBSECTIONS, FIRST_ARABIC_PAGE, LONG_BOOK_BODY_REPEATS)];
const longBook = buildDocument({ id: 'mock-big', title: 'The Long Book (15 chapters, about 7,000 sentences)', sourceFileName: 'the-long-book.pdf', pageCount: lastPage(longBookBlocks), firstArabicPage: FIRST_ARABIC_PAGE, lastSentenceId: null }, longBookBlocks);
/** "Continue" lands mid-book, a few sentences into chapter 7, section 3. */
const longBookResume = longBook.toc.find((entry) => entry.title.startsWith(LONG_BOOK_RESUME_SECTION));
const big: OpenedDocument = { ...longBook, lastSentenceId: longBookResume ? longBookResume.sentenceId + LONG_BOOK_RESUME_OFFSET : null };

/** No headings at all, so its `toc` is empty: the chapters panel's empty state. */
const flat = buildDocument({ id: 'mock-flat', title: 'Meeting Notes (no chapters)', sourceFileName: 'meeting-notes.pdf', pageCount: 18, firstArabicPage: FIRST_ARABIC_PAGE, lastSentenceId: null }, CHAPTER.filter((item) => item.kind !== 'heading'));

/** Heard to its end. */
const finished: OpenedDocument = { ...flat, id: 'mock-finished', title: 'Lamps of the North', sourceFileName: 'lamps-of-the-north.pdf', lastSentenceId: countSentences(flat) - 1 };

/** In-memory library. Lost on reload, which is fine for a mock. */
export const documents = new Map<string, OpenedDocument>([[calm.id, calm], [big.id, big], [flat.id, flat], [finished.id, finished]]);

export const summaries: DocumentSummary[] = [
  summarize(calm, new Date(Date.now() - 12 * DAY_MS).toISOString(), hoursAgo(2)),
  summarize(big, new Date(Date.now() - 3 * DAY_MS).toISOString(), hoursAgo(26)),
  summarize(flat, new Date(Date.now() - 5 * DAY_MS).toISOString(), hoursAgo(50)),
  summarize(finished, new Date(Date.now() - 30 * DAY_MS).toISOString(), hoursAgo(24 * 8)),
  // Listed but not stored: opening it exercises the DocumentNotFound path.
  { id: 'mock-missing', title: 'Quarterly Notes', pdfTitle: 'Quarterly Notes', listenedAt: null, sourceFileName: 'quarterly-notes.pdf', pageCount: 42, sentenceCount: 900, cleanerVersion: 3, addedAt: new Date(Date.now() - 40 * DAY_MS).toISOString(), lastOpenedAt: new Date(Date.now() - 9 * DAY_MS).toISOString(), lastSentenceId: 310, reading: null },
];

/** Books of an older version: nobody has counted them yet. */
export const uncounted = new Set<string>();

/** Not in the list (the `damaged` scenario). A file with its name repairs it. */
export const damagedBooks: DamagedBook[] = [{ id: 'mock-damaged', title: 'The Bird Atlas', sourceFileName: 'bird-atlas.pdf' }];

/** The `manyBooks` scenario: a full shelf, half of it not counted yet. */
export const fillShelf = (count: number): void => {
  for (let at = 1; at <= count; at += 1) {
    const id = `mock-shelf-${at}`;
    const document: OpenedDocument = { ...flat, id, title: `Garden Diary, Part ${at}`, sourceFileName: `garden-diary-${at}.pdf` };
    documents.set(id, document);
    summaries.push(summarize(document, hoursAgo(24 * 30 + at), hoursAgo(24 * 20 + at)));
    if (at % 2 === 0) uncounted.add(id);
  }
};

/** A newly "imported" file gets the sample content under its own id and title. */
export const addImported = (file: File): { summary: DocumentSummary; alreadyInLibrary: boolean } => {
  const id = `mock-import-${file.name}-${file.size}`;
  const now = new Date().toISOString();
  const repaired = damagedBooks.findIndex((book) => book.sourceFileName === file.name);
  if (repaired !== -1) damagedBooks.splice(repaired, 1);
  const existing = summaries.find((summary) => summary.id === id);
  if (existing) {
    existing.lastOpenedAt = now;
    return { summary: existing, alreadyInLibrary: true };
  }
  const title = file.name.replace(/\.pdf$/i, '').replace(/[-_]+/g, ' ').trim() || 'Untitled';
  const document: OpenedDocument = { ...calm, id, title, sourceFileName: file.name, lastSentenceId: null };
  documents.set(id, document);
  const summary = summarize(document, now, now);
  summaries.unshift(summary);
  return { summary, alreadyInLibrary: false };
};

export const findSentenceText = (documentId: string, sentenceId: number): string | null => {
  const document = documents.get(documentId);
  if (!document) return null;
  return allSentences(document).find((sentence) => sentence.id === sentenceId)?.text ?? null;
};
