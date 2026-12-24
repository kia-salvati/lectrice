import type { Bookmark } from '../types/api';
import type { Block, CleanDocument } from '../types/document';

const FIRST_WORDS_CHARS = 90;

/** In one line. */
export const firstWordsOf = (text: string): string => {
  const line = text.trim().replace(/\s+/g, ' ');
  if (line.length <= FIRST_WORDS_CHARS) return line;
  const words = line.slice(0, FIRST_WORDS_CHARS + 1);
  return `${words.slice(0, Math.max(words.lastIndexOf(' '), FIRST_WORDS_CHARS / 2)).trimEnd()}…`;
};

export interface BookmarkedText { firstWords: string; pageIndex: number; blockIndex: number; }

/** What stands at each of these sentences. A cue ("Code example.") says nothing, so its block's own first words are shown. */
export const bookmarkedTexts = (document: CleanDocument, sentenceIds: ReadonlySet<number>): Map<number, BookmarkedText> => {
  const texts = new Map<number, BookmarkedText>();
  if (sentenceIds.size === 0) return texts;
  document.blocks.forEach((block, blockIndex) => {
    if ('cue' in block && block.cue && sentenceIds.has(block.cue.id)) texts.set(block.cue.id, { firstWords: firstWordsOf(block.text), pageIndex: block.pageIndex, blockIndex });
    for (const sentence of block.sentences) {
      if (sentenceIds.has(sentence.id)) texts.set(sentence.id, { firstWords: firstWordsOf(sentence.text), pageIndex: sentence.pageIndex, blockIndex });
    }
  });
  return texts;
};

/** Not saved (only the sentence that is read shows that), saved, saved with a note. */
export type SignState = 'empty' | 'saved' | 'noted';
type SavedState = Exclude<SignState, 'empty'>;

export const signStateOf = (bookmark: Bookmark | undefined): SignState => {
  if (bookmark === undefined) return 'empty';
  return bookmark.note === undefined ? 'saved' : 'noted';
};

/** After a sentence with a note in the string of `marksByBlock`. */
const NOTED = 'n';

/** Block index → its bookmarked sentences and which of them have a note, as one string: equal strings let unchanged blocks stay as they are drawn. */
export const marksByBlock = (texts: ReadonlyMap<number, BookmarkedText>, noted: ReadonlySet<number>): Map<number, string> => {
  const marks = new Map<number, string>();
  for (const [sentenceId, { blockIndex }] of texts) {
    const mark = noted.has(sentenceId) ? `${sentenceId}${NOTED}` : String(sentenceId);
    marks.set(blockIndex, marks.has(blockIndex) ? `${marks.get(blockIndex)},${mark}` : mark);
  }
  return marks;
};

export const parseMarks = (marks: string): ReadonlyMap<number, SavedState> => new Map(marks === '' ? [] : marks.split(',').map((mark) => [Number.parseInt(mark, 10), mark.endsWith(NOTED) ? 'noted' : 'saved']));

/** The one sign of a code or table box: for the sentence that is read there, else for a saved one, with a note first. */
const signsOfBox = (saved: ReadonlyMap<number, SavedState>, activeSentenceId: number | null): SentenceSign[] => {
  if (activeSentenceId !== null) return [{ sentenceId: activeSentenceId, state: saved.get(activeSentenceId) ?? 'empty' }];
  const signs = Array.from(saved, ([sentenceId, state]) => ({ sentenceId, state }));
  return (signs.some(({ state }) => state === 'noted') ? signs.filter(({ state }) => state === 'noted') : signs).slice(0, 1);
};

export interface SentenceSign { sentenceId: number; state: SignState; }

/** The signs beside a block, in the order of its sentences: every saved one, and the one that is read. */
export const signsOf = (block: Block, saved: ReadonlyMap<number, SavedState>, activeSentenceId: number | null): SentenceSign[] => {
  if (block.kind === 'code' || block.kind === 'table') return signsOfBox(saved, activeSentenceId);
  return block.sentences.flatMap(({ id }): SentenceSign[] => {
    const state = saved.get(id) ?? (id === activeSentenceId ? 'empty' : null);
    return state === null ? [] : [{ sentenceId: id, state }];
  });
};
