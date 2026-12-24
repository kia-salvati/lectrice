import type { Bookmark, SearchRequest, SearchResults } from '../../types/api';
import type { DocumentId, OpenedDocument } from '../../types/document';
import { findSpans, foldQuery } from '../../utils/fold';
import type { Span } from '../../utils/fold';
import { MAX_NOTE_LENGTH } from '../../utils/noteText';

const PAGE_SIZE = 100;
const CONTEXT_CHARS = 40;

const bookmarks = new Map<DocumentId, Map<number, Bookmark>>();
const bookmarksOf = (id: DocumentId): Map<number, Bookmark> => {
  const kept = bookmarks.get(id) ?? new Map<number, Bookmark>();
  bookmarks.set(id, kept);
  return kept;
};

export const listMockBookmarks = (id: DocumentId): Bookmark[] => [...bookmarksOf(id).values()].sort((a, b) => a.sentenceId - b.sentenceId);

/** The core's `clean_note`, near enough: tidy lines, at most one empty one in a row. */
const cleanMockNote = (typed: string): string => [...typed.split('\n').map((line) => line.replace(/\s+/g, ' ').trim()).join('\n').replace(/\n{3,}/g, '\n\n').trim()].slice(0, MAX_NOTE_LENGTH).join('');

export const setMockBookmark = (id: DocumentId, sentenceId: number, typed: string | null): Bookmark => {
  const kept = bookmarksOf(id);
  const there = kept.get(sentenceId);
  if (there !== undefined && typed === null) return there;
  const note = cleanMockNote(typed ?? '');
  const now = new Date().toISOString();
  const bookmark: Bookmark = { sentenceId, createdAt: there?.createdAt ?? now, ...(note === '' ? {} : { note, notedAt: now }) };
  kept.set(sentenceId, bookmark);
  return bookmark;
};

export const deleteMockBookmark = (id: DocumentId, sentenceId: number): void => {
  bookmarksOf(id).delete(sentenceId);
};

const around = (text: string, { start, end }: Span) => ({
  before: `${start > CONTEXT_CHARS ? '…' : ''}${text.slice(Math.max(0, start - CONTEXT_CHARS), start)}`,
  match: text.slice(start, end),
  after: `${text.slice(end, end + CONTEXT_CHARS)}${end + CONTEXT_CHARS < text.length ? '…' : ''}`,
});

/** Sentence by sentence, near enough to the core's search for the screens. */
export const searchMockDocument = (document: OpenedDocument, { query, offset }: SearchRequest): SearchResults => {
  const folded = foldQuery(query);
  const sentences = document.blocks.flatMap((block) => block.sentences);
  const places = sentences.flatMap(({ id, text, pageIndex }) => findSpans(text, folded).map((span) => ({ sentenceId: id, pageIndex, ...around(text, span) })));
  const notes = offset > 0 ? [] : listMockBookmarks(document.id).flatMap(({ sentenceId, note = '' }) => {
    const text = note.replace(/\s+/g, ' ');
    return findSpans(text, folded, 1).map((span) => ({ sentenceId, pageIndex: sentences.find((sentence) => sentence.id === sentenceId)?.pageIndex ?? 1, ...around(text, span) }));
  });
  return { total: places.length, items: places.slice(offset, offset + PAGE_SIZE), notes };
};
