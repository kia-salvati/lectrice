/** SHA-256 of the PDF bytes, hex. */
export type DocumentId = string;

/** Maps one PDF page (1-based) to the label printed on it ("xii", "37"). */
export interface PageLabel { index: number; label: string; }

/**
 * `speechText` is what the server speaks when it differs from `text` (left out when they're the same).
 * `""` means there is nothing to say (a URL-only line, a bibliography entry): shown, but playback skips it.
 */
export interface Sentence { id: number; text: string; pageIndex: number; speechText?: string; }

export type HeadingLevel = 1 | 2 | 3 | 4 | 5 | 6;

interface BlockBase { id: number; pageIndex: number; sentences: Sentence[]; }

export interface HeadingBlock extends BlockBase { kind: 'heading'; level: HeadingLevel; }
export interface ParagraphBlock extends BlockBase { kind: 'paragraph'; }
export interface ListItemBlock extends BlockBase { kind: 'listItem'; }
export interface NoteBlock extends BlockBase { kind: 'note'; }

/**
 * A footnote, right after the block that carries its mark. Its text starts with the mark (`¹ The lamp…`), in raised characters
 * that are never spoken. Playback reads it only while "Read footnotes aloud" is on.
 */
export interface FootnoteBlock extends BlockBase { kind: 'footnote'; spoken: false; }

/** What playback reads besides the text: code, tables and captions instead of their cue, and footnotes. */
export interface ReadAloud { skippedBlocks: boolean; footnotes: boolean; }

/**
 * Shown, but skipped by playback unless "Read code & tables aloud" is on.
 * `text` keeps the original layout (line breaks) for display; `sentences` are what gets read when the switch is on.
 * `cue` (code and tables only) is a short spoken stand-in ("Code example."), never displayed.
 */
export interface SkippedBlock extends BlockBase { kind: 'code' | 'table' | 'caption'; spoken: false; text: string; cue?: Sentence; }

/** `width` and `height` are pixels; `columnShare` (0–1) is how much of the text column the figure filled in the PDF. */
export interface FigureImage { id: string; width: number; height: number; columnShare: number; }

/**
 * A picture from the PDF, shown at its place and never spoken: no sentences, so playback passes over it.
 * `image` is missing when the figure could not be rendered; a short note is shown instead.
 */
export interface FigureBlock extends BlockBase { kind: 'figure'; spoken: false; sentences: []; image?: FigureImage; }

export type SpokenBlock = HeadingBlock | ParagraphBlock | ListItemBlock | NoteBlock;
export type Block = SpokenBlock | FootnoteBlock | SkippedBlock | FigureBlock;

/** 1 = the book's top level (a part or a chapter), 2 = sub-chapter, 3 = below that. Never deeper. */
export type TocLevel = 1 | 2 | 3;

/**
 * One table-of-contents line (spec §5). The list is flat and in reading order: `sentenceId` strictly increases,
 * and a level is at most one deeper than the entry before. `sentenceId` is the part's first sentence (jump target);
 * `pageIndex` is that sentence's PDF page (show its printed label from `pages`).
 */
export interface TocEntry { id: number; title: string; level: TocLevel; sentenceId: number; pageIndex: number; }

/** The saved, cleaned document (spec §5). Named CleanDocument so it never shadows the DOM's global `Document` type. */
export interface CleanDocument {
  id: DocumentId;
  title: string;
  sourceFileName: string;
  pageCount: number;
  cleanerVersion: number;
  pages: PageLabel[];
  /** Empty when the PDF has neither bookmarks nor detected headings. */
  toc: TocEntry[];
  blocks: Block[];
}

/** For what is drawn or counted from the text alone: a book with another name or place is another object, its `blocks` stay. */
export type BookText = Pick<CleanDocument, 'blocks'>;

/** GET /api/documents/{id}: the §5 document plus where the reader stopped (spec §7), used for "Continue". */
export interface OpenedDocument extends CleanDocument {
  lastSentenceId: number | null;
  /** When that place was last read aloud (ISO 8601, UTC); null when the reader only moved there. */
  listenedAt: string | null;
}

/** How much there is to hear: characters of the spoken text, and how many pauses of each kind come after its sentences. */
export interface SpokenLength { chars: number; sentenceBreaks: number; paragraphBreaks: number; titleBreaks: number; }

/** What is left of a book from the start of the sentence it stands at, apart for what is read only on request. */
export interface ReadingProgress {
  /** No text comes after that sentence. */
  isFinished: boolean;
  /** `cues` stand in for `skipped` (code, tables, captions). */
  left: Record<'text' | 'cues' | 'skipped' | 'footnotes', SpokenLength>;
}

export interface DocumentSummary {
  id: DocumentId;
  /** The name the reader gave it, else the PDF's own. */
  title: string;
  pdfTitle: string;
  sourceFileName: string;
  pageCount: number;
  sentenceCount: number;
  /** Older than the server's cleaner: opening the document cleans it again first. */
  cleanerVersion: number;
  /** ISO 8601 timestamps in UTC: "2026-10-21T18:04:00Z". */
  addedAt: string;
  lastOpenedAt: string;
  /** When its place was last read aloud; null when the reader only moved there. */
  listenedAt: string | null;
  lastSentenceId: number | null;
  /** Null: not counted yet, in a book of an older version. `getDocumentSummary` counts it; null there, too: its text can't be read. */
  reading: ReadingProgress | null;
}

/** GET /api/documents/damaged: a book the list leaves out because its saved data can't be read. What could still be found of its names. */
export interface DamagedBook { id: DocumentId; title: string | null; sourceFileName: string | null; }

/** GET /api/documents/{id}/summary. `isOutdated`: opening the document cleans it again first, which takes seconds. False, too, when that can't work for its PDF. */
export interface DocumentOverview extends DocumentSummary { isOutdated: boolean; }
