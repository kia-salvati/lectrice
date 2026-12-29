import './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { bookOf, createServer, openPlayerPage } from './harness/playerPage.ts';
import type { Block } from '../src/types/document.ts';
import { keepSame } from '../src/utils/sameData.ts';
import { textSections } from '../src/utils/textSections.ts';

test('what says the same stays the same object, whatever kind of block it is', () => {
  const blocks = (): unknown[] => [
    { kind: 'heading', id: 0, level: 1, pageIndex: 1, sentences: [{ id: 0, text: 'Title', pageIndex: 1 }] },
    { kind: 'code', id: 1, pageIndex: 1, spoken: false, text: 'let a;', cue: { id: 1, text: 'Code example.', pageIndex: 1 }, sentences: [{ id: 2, text: 'let a;', pageIndex: 1, speechText: '' }] },
    { kind: 'figure', id: 2, pageIndex: 2, spoken: false, sentences: [], image: { id: 'f1', width: 10, height: 20, columnShare: 0.5 } },
  ];
  const before = blocks();
  assert.equal(keepSame(before, blocks()), before);
  const others: ((changed: Record<string, never>[]) => unknown)[] = [
    (changed) => Object.assign(changed[0], { level: 2 }),
    (changed) => Object.assign(changed[1].sentences[0], { speechText: 'let a' }),
    (changed) => Object.assign(changed[1].cue, { text: 'Code.' }),
    (changed) => Object.assign(changed[2].image, { width: 11 }),
    (changed) => delete changed[2].image,
    (changed) => changed.pop(),
    (changed) => changed.push(changed[0]),
  ];
  for (const change of others) {
    const now = blocks();
    change(now as Record<string, never>[]);
    assert.equal(keepSame(before, now), now);
  }
});

const openKite = async (t: Parameters<typeof openPlayerPage>[0]) => {
  const server = createServer();
  const page = await openPlayerPage(t);
  await page.change({ book: 'kite' });
  await page.act(() => { page.store.togglePlay(); });
  return { server, page };
};

test('the PDF of the book that is read is added again, or the book gets another name: its text, and what is counted from it, stay as they are', async (t) => {
  const { page } = await openKite(t);
  const { shown, playback } = page.seen;
  await page.act(() => page.readBookAgain('kite'));
  assert.ok(page.store.heardDocument('kite')?.blocks === shown?.blocks && page.seen.shown?.blocks === shown?.blocks);
  await page.act(() => page.store.renameBook('kite', 'A paper kite'));
  assert.equal(page.seen.shown?.title, 'A paper kite');
  assert.ok(page.seen.shown?.blocks === shown?.blocks && page.seen.playback?.order === playback?.order);
});

test('a book on the screen that is heard from now on keeps its text, wherever the player had it from', async (t) => {
  const { page } = await openKite(t);
  await page.change({ book: 'lamp' });
  const before = page.seen.shown?.blocks;
  // From the library's ▶, or "Go back to it": the player has read the book for itself.
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  assert.deepEqual(page.now(), ['lamp', 'playing', 10]);
  assert.ok(page.seen.shown?.blocks === before && page.store.heardDocument('lamp')?.blocks === before);
});

test('the PDF of a book that waits or is only shown is added again: its place stays, also if the server has an older one', async (t) => {
  const { server, page } = await openKite(t);
  await page.act(() => page.store.step(1));
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  server.places.set('kite', 10);
  await page.act(() => page.readBookAgain('kite'));
  assert.equal(page.seen.shown?.lastSentenceId, 11);
  await page.act(() => page.store.goBackToWaiting());
  assert.deepEqual(page.now(), ['kite', 'playing', 11]);
});

test('a book that waits for "Go back to it" gets another text: it is read on at the place the server moved', async (t) => {
  const { server, page } = await openKite(t);
  await page.change({ book: null });
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  server.texts.set('kite', bookOf('kite', {}, 'Line'));
  server.places.set('kite', 14);
  await page.act(() => page.readBookAgain('kite'));
  await page.act(() => page.store.goBackToWaiting());
  assert.deepEqual([page.now(), page.store.heardDocument('kite')?.blocks[0].sentences[0].text], [['kite', 'playing', 14], 'Line 0 of the kite.']);
});

test('the same words on another page are another place: the reading goes on where the server moved it', async (t) => {
  const { server, page } = await openKite(t);
  const moved = bookOf('kite');
  moved.blocks[0].sentences[10].pageIndex = 7;
  server.texts.set('kite', moved);
  server.places.set('kite', 14);
  await page.act(() => page.readBookAgain('kite'));
  assert.deepEqual(page.now(), ['kite', 'playing', 14]);
});

const paragraphs = (count: number): Block[] => Array.from({ length: count }, (_, id) => ({ kind: 'paragraph', id, pageIndex: 1, sentences: [{ id, text: 'A line of an invented book.', pageIndex: 1 }] }));

/** `long-text.md` allows one short piece of work at a time. */
test('another text in the same sections does not have the look of the whole book written in one piece', async (t) => {
  const app = await openApp();
  after(() => app.close());
  const { useSectionedText } = await app.load<typeof import('../src/components/ReadingView/useSectionedText.ts')>('/src/components/ReadingView/useSectionedText.ts');
  Object.assign(globalThis, { innerHeight: 800, scrollY: 0, scrollBy: () => {}, requestAnimationFrame: () => 0, matchMedia: () => ({ matches: false, addEventListener: () => {} }), ResizeObserver: class { observe() {} disconnect() {} } });
  const state = { isBuilt: (_at: number): boolean => false, written: new Set<number>() };
  const box = (at: number) => ({ get firstChild() { return state.isBuilt(at) ? {} : null; }, dataset: {}, style: { width: '', height: '', setProperty: () => { state.written.add(at); } }, toggleAttribute: () => {}, children: [], getBoundingClientRect: () => ({ top: at * 1000, bottom: at * 1000 + 1000, width: 600 }) });
  const count = textSections(paragraphs(1200)).length;
  const boxes = Array.from({ length: count }, (_, at) => box(at));
  const ruler = box(-1);
  const articleRef = { current: { querySelector: () => ruler, querySelectorAll: () => boxes } as unknown as HTMLElement };
  const text = await renderHook(({ blocks }: { blocks: readonly Block[] }) => useSectionedText(articleRef, blocks, [0], true), { blocks: paragraphs(1200) });
  t.after(() => text.unmount());
  state.isBuilt = (at) => text.now.built.has(at);
  for (let turn = 0; turn < 400 && text.now.built.size < count; turn += 1) {
    await text.after(() => {});
    await new Promise((resolve) => { setTimeout(resolve, 5); });
  }
  assert.equal(text.now.built.size, count);
  await new Promise((resolve) => { setTimeout(resolve, 100); });
  state.written.clear();
  t.mock.timers.enable({ apis: ['setTimeout'] });
  await text.rerender({ blocks: paragraphs(1200) });
  assert.ok(state.written.size < 5, `${state.written.size} of ${count} sections at once`);
});
