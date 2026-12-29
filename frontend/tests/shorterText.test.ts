import './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, refused, serve } from './harness/server.ts';
import type { Bookmark } from '../src/types/api.ts';
import type { Block } from '../src/types/document.ts';
import { movedSentence } from '../src/utils/movedSentence.ts';
import { textSections } from '../src/utils/textSections.ts';

const app = await openApp();
after(() => app.close());
const { useSectionedText } = await app.load<typeof import('../src/components/ReadingView/useSectionedText.ts')>('/src/components/ReadingView/useSectionedText.ts');
const { useBookmarks } = await app.load<typeof import('../src/hooks/useBookmarks.ts')>('/src/hooks/useBookmarks.ts');
const { NoteCard, NoteDialog } = await app.load<typeof import('../src/components/NoteCard/NoteCard.tsx')>('/src/components/NoteCard/NoteCard.tsx');
const { ReaderNoteCard } = await app.load<typeof import('../src/pages/ReaderPage/ReaderNoteCard.tsx')>('/src/pages/ReaderPage/ReaderNoteCard.tsx');
const { useNoteCard } = await app.load<typeof import('../src/hooks/useNoteCard.ts')>('/src/hooks/useNoteCard.ts');

/** One sentence each: its words, and its page if that isn't 1. */
const textOf = (...sentences: (string | [string, number])[]): Block[] => sentences.map((sentence, id) => {
  const [text, pageIndex] = typeof sentence === 'string' ? [sentence, 1] as const : sentence;
  return { kind: 'paragraph', id, pageIndex, sentences: [{ id, text, pageIndex }] };
});
const paragraphs = (count: number): Block[] => textOf(...Array.from({ length: count }, () => 'A line of an invented book.'));

/** As many empty boxes as React would draw for this text. */
const articleOf = (state: { blocks: readonly Block[]; isBuilt: (at: number) => boolean }) => {
  const box = (at: number) => ({ get firstChild() { return state.isBuilt(at) ? {} : null; }, dataset: {}, style: { width: '', height: '', setProperty: () => {} }, toggleAttribute: () => {}, querySelectorAll: () => [], children: [], getBoundingClientRect: () => ({ top: 0, bottom: 100, width: 600 }) });
  const boxes = new Map<number, ReturnType<typeof box>>();
  const boxAt = (at: number) => {
    if (!boxes.has(at)) boxes.set(at, box(at));
    return boxes.get(at);
  };
  const ruler = box(-1);
  return { querySelector: () => ruler, querySelectorAll: () => textSections(state.blocks).map((_, at) => boxAt(at)) };
};

test('the text of the book on the screen was made again and is shorter: the page goes on', async (t) => {
  Object.assign(globalThis, { innerHeight: 800, scrollY: 0, scrollBy: () => {}, requestAnimationFrame: () => 0, matchMedia: () => ({ matches: false, addEventListener: () => {} }), ResizeObserver: class { observe() {} disconnect() {} } });
  const state = { blocks: paragraphs(400) as readonly Block[], isBuilt: (_at: number): boolean => false };
  const articleRef = { current: articleOf(state) as unknown as HTMLElement };
  const text = await renderHook(({ blocks }: { blocks: readonly Block[] }) => useSectionedText(articleRef, blocks, [0], true), { blocks: state.blocks });
  t.after(() => text.unmount());
  state.isBuilt = (at) => text.now.built.has(at);
  // The rest of the book is built piece by piece.
  for (let turn = 0; turn < 200 && text.now.built.size < text.now.sections.length; turn += 1) {
    await text.after(() => {});
    await new Promise((resolve) => { setTimeout(resolve, 5); });
  }
  assert.deepEqual([text.now.built.size, text.now.sections.length], [7, 7]);
  state.blocks = paragraphs(200);
  await text.rerender({ blocks: state.blocks });
  assert.equal(text.now.sections.length, 4);
});

test('a sentence is found again in a text that was made again, near its page only, else what is nearest to that', () => {
  const before = textOf('Title', 'Yes.', 'The boat left.', ['Yes.', 2], ['It rained.', 2], ['The end.', 9]);
  const now = textOf('Yes.', 'The boat left.', ['Yes.', 2], ['The rain began.', 3], ['It rained.', 7]);
  assert.deepEqual([1, 2, 3].map((id) => movedSentence(before, now, id)), [0, 1, 2]);
  assert.equal(movedSentence(before, now, 4), 2, 'its words are on another page now');
  assert.equal(movedSentence(before, now, 5), 4);
  assert.deepEqual([movedSentence(before, now, 99), movedSentence(before, [], 1)], [4, null]);
});

/** A book with its bookmarks on the server, which moves them with the text. */
const openNotes = async (t: Parameters<NonNullable<Parameters<typeof test>[1]>>[0], blocks: Block[]) => {
  t.mock.method(console, 'error', () => {});
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const server = { kept: [{ sentenceId: 3, createdAt: '2026-12-20T18:00:00Z', note: 'Tides' }] as Bookmark[], count: blocks.length, saved: [] as string[] };
  serve(({ method, url, init }) => {
    if (method === 'GET') return json({ items: server.kept });
    const sentenceId = Number(url.pathname.split('/').at(-1));
    if (sentenceId >= server.count) return refused('SentenceNotFound', 1102, 'Sentence not found.', 404);
    const { note } = JSON.parse(String(init.body)) as { note: string | null };
    server.saved.push(`${sentenceId} ${note}`);
    return json({ sentenceId, createdAt: '2026-12-20T18:00:00Z', ...(note === null ? {} : { note }) });
  });
  const hook = await renderHook((text: Block[]) => {
    const bookmarks = useBookmarks('lamp-book', text);
    return { bookmarks, notes: useNoteCard('lamp-book', text, bookmarks) };
  }, blocks);
  t.after(() => hook.unmount());
  return {
    server,
    get notes() { return hook.now.notes; },
    get card() { return hook.now.notes.card; },
    get message() { return hook.now.notes.message; },
    get marked() { return hook.now.bookmarks.items.map(({ sentenceId }) => sentenceId); },
    act: (action: (notes: typeof hook.now.notes) => void) => hook.after(() => action(hook.now.notes)),
    /** The server has moved its bookmarks with it. */
    newText: (text: Block[], ...marked: number[]) => {
      server.count = text.length;
      server.kept = server.kept.map((bookmark, at) => ({ ...bookmark, sentenceId: marked[at] }));
      return hook.rerender(text);
    },
  };
};

test('a note is written while the text of its book is made again: it goes along with its sentence, with every letter, and is saved there', async (t) => {
  const book = await openNotes(t, textOf('Title', 'Index', 'The sea.', 'The boat left.'));
  await book.act((notes) => notes.press(3));
  await book.act((notes) => notes.edit());
  await book.act((notes) => notes.write('Tides and wind'));
  await book.newText(textOf('The sea.', 'The boat left.'), 1);
  assert.deepEqual([book.card?.sentenceId, book.card?.isWriting, book.card?.startText, book.marked], [1, true, 'Tides and wind', [1]]);
  await book.act((notes) => notes.close());
  assert.deepEqual([book.card, book.server.saved], [null, ['1 Tides and wind']]);
});

test('its sentence is gone altogether: the note stands at the nearest one', async (t) => {
  const book = await openNotes(t, textOf('Title', 'Index', 'The sea.', 'The boat left.'));
  await book.act((notes) => notes.press(3));
  await book.act((notes) => notes.edit());
  await book.newText(textOf('Title', 'The sea.'), 1);
  assert.deepEqual([book.card?.sentenceId, book.card?.isWriting, book.card?.startText], [1, true, 'Tides']);
});

test('a note that was left at a sentence the text no longer has is seen all the same, in the middle of the window', async (t) => {
  const book = await openNotes(t, textOf('Title', 'The sea.'));
  await book.act((notes) => notes.openLeftNote({ documentId: 'lamp-book', sentenceId: 7, note: 'Tides', before: '', problem: 'The note was not saved.' }));
  const drawn = (text: { firstWords: string; pageIndex: number; blockIndex: number } | undefined) => ReaderNoteCard({ card: book.card!, notes: book.notes, note: null, text, pageText: '', onFieldFocus: () => {} }).type;
  assert.equal(drawn(undefined), NoteDialog);
  assert.equal(drawn({ firstWords: 'The sea.', pageIndex: 1, blockIndex: 1 }), NoteCard);
  await book.act((notes) => notes.close());
  assert.deepEqual([book.card?.isWriting, book.card?.problem === null], [true, false], 'the server has no such sentence: it says so, and the text is there to be copied');
});

test('"Undo" of what was done in the old text goes with it, because it would change another sentence', async (t) => {
  const book = await openNotes(t, textOf('Title', 'Index', 'The sea.', 'The boat left.'));
  await book.act((notes) => notes.press(2));
  assert.equal(book.message?.kind, 'bookmarked');
  await book.newText(textOf('The sea.', 'The boat left.'), 1);
  assert.equal(book.message, null);
});
