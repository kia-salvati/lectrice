import './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, nothing, refused, serve } from './harness/server.ts';
import type { CleanDocument } from '../src/types/document.ts';
import { blocksBetween } from '../src/utils/blocksInView.ts';
import { firstSentenceBelow } from '../src/utils/firstInView.ts';
import { bookmarkedTexts, firstWordsOf, marksByBlock, parseMarks, signsOf } from '../src/utils/bookmarkText.ts';
import { findSpans, foldQuery, foldText } from '../src/utils/fold.ts';
import { signSlots } from '../src/utils/signSlots.ts';
import { MAX_MARKED_CHARS, MAX_MARKS_PER_BLOCK, foundPlaces } from '../src/utils/foundPlaces.ts';

const app = await openApp();
after(() => app.close());
const { useBookSearch } = await app.load<typeof import('../src/hooks/useBookSearch.ts')>('/src/hooks/useBookSearch.ts');

test('found whatever the capitals, accents, quotes, dashes and gaps', () => {
  const found = (text: string, query: string) => findSpans(text, foldQuery(query)).map(({ start, end }) => text.slice(start, end));
  assert.deepEqual(found('The Café by the café.', 'CAFE'), ['Café', 'café']);
  assert.deepEqual(found('A cafe\u0301 with a composed accent', 'café'), ['cafe\u0301']);
  assert.deepEqual(found('It’s “quite” well–known', '"quite" well-known'), ['“quite” well–known']);
  assert.deepEqual(found('a ﬁne ofﬁce', 'fi'), ['ﬁ', 'ﬁ']);
  assert.deepEqual(found('light\u00adhouse', 'lighthouse'), ['light\u00adhouse']);
  assert.deepEqual(found('two\n  lines', 'two lines'), ['two\n  lines']);
  assert.deepEqual(found('İstanbul and x²', 'istanbul'), ['İstanbul']);
  assert.deepEqual(found('x² + y²', 'x2'), ['x²']);
  assert.deepEqual(found('aaaa', 'aa'), ['aa', 'aa']);
  assert.deepEqual(found('anything', ' '), []);
});

/** A copy of the text at each space would make this take minutes; without one it is a fraction of a second. */
test('a paragraph of a million characters is searched in a moment', () => {
  const started = performance.now();
  const { text } = foldText('stone garden river light '.repeat(40_000));
  assert.equal(text.length, 1_000_000);
  assert.ok(performance.now() - started < 10_000, `${performance.now() - started} ms`);
  assert.equal(findSpans('aaaa', 'a', 3).length, 3, 'no more than asked for');
});

test('found words are placed in the pieces the page shows, and never too many of them', () => {
  const found = (pieces: string[], query: string) => foundPlaces(pieces, foldQuery(query)).map(({ first, last }) => [first.piece, first.offset, last.piece, last.offset]);
  assert.deepEqual(found(['The old ', '', 'lamp. ', 'Lamp by lamp'], 'lamp'), [[2, 0, 2, 3], [3, 0, 3, 3], [3, 8, 3, 11]]);
  assert.deepEqual(found(['An old', ' ', 'lamp'], 'old lamp'), [[0, 3, 2, 3]], 'from one piece into another');
  assert.deepEqual(found([], 'lamp'), []);
  assert.equal(foundPlaces(['a '.repeat(MAX_MARKED_CHARS / 2)], 'a').length, MAX_MARKS_PER_BLOCK);
  assert.deepEqual(foundPlaces(['a '.repeat(MAX_MARKED_CHARS / 2), 'a'], 'a'), [], 'too long a block has no marks');
});

test('the blocks near the view are found without looking at all of them', () => {
  const HEIGHT = 50;
  let looks = 0;
  const blocks = Array.from({ length: 10_000 }, (_, at) => ({ getBoundingClientRect: () => {
    looks += 1;
    return { top: (at - 5_000) * HEIGHT, bottom: (at - 4_999) * HEIGHT } as DOMRect;
  } }));
  assert.deepEqual(blocksBetween(blocks, -100, 200), [4_998, 5_004]);
  assert.ok(looks < 30, `${looks} looks`);
  assert.deepEqual(blocksBetween(blocks, 1e9, 2e9), [10_000, 10_000]);
  assert.deepEqual(blocksBetween([], 0, 100), [0, 0]);
});

const book = {
  blocks: [
    { id: 0, kind: 'heading', level: 1, pageIndex: 1, sentences: [{ id: 0, text: 'The Lamp', pageIndex: 1 }] },
    { id: 1, kind: 'code', spoken: false, pageIndex: 1, text: 'light(lamp)\nwait()', cue: { id: 1, text: 'Code example.', pageIndex: 1 }, sentences: [{ id: 2, text: 'light lamp', pageIndex: 1 }] },
    { id: 2, kind: 'paragraph', pageIndex: 1, sentences: [{ id: 3, text: `A ${'very '.repeat(40)}long sentence.`, pageIndex: 1 }, { id: 4, text: 'The next page.', pageIndex: 2 }] },
  ],
} as unknown as CleanDocument;

test('a bookmark shows its first words and page; a cue shows its block', () => {
  const texts = bookmarkedTexts(book, new Set([1, 3, 4]));
  assert.deepEqual(texts.get(1), { firstWords: 'light(lamp) wait()', pageIndex: 1, blockIndex: 1 });
  assert.ok((texts.get(3)?.firstWords.length ?? 0) <= 91 && texts.get(3)?.firstWords.endsWith('very…'));
  assert.deepEqual(texts.get(4), { firstWords: 'The next page.', pageIndex: 2, blockIndex: 2 });
  assert.ok(firstWordsOf(`Ebb\n\n${'and flood '.repeat(99)}`).startsWith('Ebb and flood') && firstWordsOf('tides '.repeat(160)).length <= 91, 'a note names its menu');
  assert.deepEqual([...marksByBlock(texts, new Set([4]))], [[1, '1'], [2, '3,4n']]);
  assert.deepEqual([[...parseMarks('3,4n')], [...parseMarks('')]], [[[3, 'saved'], [4, 'noted']], []]);
});

test('a code box has one sign: of what is read there, else of a saved line, with a note first', () => {
  const signs = (marks: string, active: number | null) => signsOf(book.blocks[1], parseMarks(marks), active).map(({ sentenceId, state }) => `${sentenceId} ${state}`);
  assert.deepEqual(signs('1,2n', 1), ['1 saved']);
  assert.deepEqual(signs('2n', 1), ['1 empty']);
  assert.deepEqual(signs('1,2n', null), ['2 noted']);
  assert.deepEqual(signs('', null), []);
});

test('a paragraph has a sign for each saved sentence and for the one that is read', () => {
  const signs = (marks: string, active: number | null) => signsOf(book.blocks[2], parseMarks(marks), active).map(({ sentenceId, state }) => `${sentenceId} ${state}`);
  assert.deepEqual(signs('4n', 3), ['3 empty', '4 noted']);
  assert.deepEqual(signs('4', 4), ['4 saved']);
  assert.deepEqual(signs('', null), []);
});

test('signs of one line stand side by side, the saved ones first', () => {
  const sign = (middle: number, isSaved = true) => ({ middle, isSaved });
  assert.deepEqual(signSlots([sign(0)]), [{ slot: 0, last: 0 }]);
  assert.deepEqual(signSlots([sign(0), sign(32)]), [{ slot: 0, last: 0 }, { slot: 0, last: 0 }]);
  assert.deepEqual(signSlots([sign(0), sign(32, false), sign(32.4), sign(64)]).map(({ slot }) => slot), [0, 1, 0, 0]);
  assert.deepEqual(signSlots([sign(0), sign(0), sign(0, false)]), [{ slot: 0, last: 2 }, { slot: 1, last: 2 }, { slot: 2, last: 2 }]);
});

test('the first sentence in view: also of a code box, which has no elements for its sentences', () => {
  const box = (top: number, bottom: number, more: object = {}) => ({ getBoundingClientRect: () => ({ top, bottom }), querySelectorAll: () => [], ...more });
  const sentence = (id: number, bottom: number) => box(0, bottom, { dataset: { sentenceId: String(id) } });
  const block = (at: number, bottom: number, sentences: object[] = []) => box(0, bottom, { dataset: { blockIndex: String(at) }, querySelectorAll: () => sentences });
  const pageOf = (...blocks: object[]) => ({ querySelectorAll: () => [box(0, 900, { firstChild: {}, children: blocks })] }) as unknown as ParentNode;
  assert.equal(firstSentenceBelow(pageOf(block(0, 20), block(2, 200, [sentence(3, 40), sentence(4, 90)])), book.blocks, 48), 4);
  assert.equal(firstSentenceBelow(pageOf(block(0, 20), block(1, 200)), book.blocks, 48), 2);
  assert.equal(firstSentenceBelow(pageOf(block(0, 20)), book.blocks, 48), null);
});

type Answer = ReturnType<typeof json>;
const server = { calls: [] as string[], cancels: 0, answers: [] as (Answer | Promise<Answer>)[] };
beforeEach(() => {
  Object.assign(server, { calls: [], cancels: 0, answers: [] });
  serve(({ method, url, init }) => {
    if (url.pathname.startsWith('/api/requests/')) {
      server.cancels += 1;
      return nothing;
    }
    const path = url.pathname.replace('/api/documents/lamp-book/', '');
    server.calls.push(`${method} ${path}${url.search}${init.body ? ` ${String(init.body)}` : ''}`);
    const answer = server.answers.shift();
    if (answer) return answer;
    assert.equal(method, 'POST');
    return json({ total: 0, items: [], notes: [] });
  });
});

const place = (sentenceId: number) => ({ sentenceId, pageIndex: 1, before: 'the ', match: 'lamp', after: '.' });

const openSearch = async (t: TestContext) => {
  t.mock.method(console, 'error', () => {});
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const hook = await renderHook(() => useBookSearch('lamp-book', book.blocks), undefined);
  t.after(() => hook.unmount());
  return { hook, type: (query: string) => hook.after(() => hook.now.setQuery(query)), wait: (ms: number) => hook.after(() => t.mock.timers.tick(ms)) };
};

test('the search waits for a pause in the typing and for two letters, and sends the words in the body', async (t) => {
  const { hook, type, wait } = await openSearch(t);
  await type('l');
  await wait(500);
  await type('la');
  await wait(149);
  await type(' Lamp ');
  await wait(149);
  assert.deepEqual(server.calls, []);
  server.answers = [json({ total: 1, items: [place(3)], notes: [] })];
  await wait(1);
  assert.deepEqual(server.calls, ['POST search {"query":"Lamp","offset":0}']);
  assert.deepEqual([hook.now.results?.total, hook.now.isSearching], [1, false]);
  await type('L');
  assert.deepEqual([hook.now.results, hook.now.foldedQuery], [null, '']);
});

test('the marks in the text wait for the answer, stay until the next one and go with the words', async (t) => {
  const { hook, type, wait } = await openSearch(t);
  server.answers = [json({ total: 1, items: [place(3)], notes: [] }), json({ total: 1, items: [place(3)], notes: [] })];
  await type('Lam');
  assert.deepEqual([hook.now.foldedQuery, hook.now.answeredQuery], ['lam', '']);
  await wait(150);
  assert.equal(hook.now.answeredQuery, 'lam');
  await type('Lamp');
  assert.equal(hook.now.answeredQuery, 'lam', 'nothing is marked for a letter that may not be the last');
  await wait(150);
  assert.equal(hook.now.answeredQuery, 'lamp');
  await type('');
  assert.deepEqual([hook.now.foldedQuery, hook.now.answeredQuery], ['', '']);
});

test('newer words cancel the older search on the server; the old answer stays until the new one', async (t) => {
  const { hook, type, wait } = await openSearch(t);
  server.answers = [json({ total: 2, items: [place(3), place(4)], notes: [] }), new Promise(() => {}), json({ total: 0, items: [], notes: [] })];
  await type('lamp');
  await wait(150);
  await type('lamps');
  await wait(150);
  assert.deepEqual([hook.now.results?.total, hook.now.isSearching], [2, true]);
  await type('lampshade');
  assert.equal(server.cancels, 1);
  await wait(150);
  assert.deepEqual([hook.now.results?.total, hook.now.isSearching], [0, false]);
});

test('more places are added at the end; the notes came with the first page and stay', async (t) => {
  const { hook, type, wait } = await openSearch(t);
  server.answers = [json({ total: 3, items: [place(3), place(4)], notes: [place(7)] }), json({ total: 3, items: [place(9)], notes: [] })];
  await type('lamp');
  await wait(150);
  await hook.after(() => hook.now.loadMore());
  assert.equal(server.calls[1], 'POST search {"query":"lamp","offset":2}');
  assert.deepEqual(hook.now.results?.items.map((item) => item.sentenceId), [3, 4, 9]);
  assert.deepEqual(hook.now.results?.notes.map((note) => note.sentenceId), [7]);
});

test('a note that changes brings the notes anew; the places in the text stay as far as they were loaded', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const hook = await renderHook((notesVersion: number) => useBookSearch('lamp-book', book.blocks, notesVersion), 0);
  t.after(() => hook.unmount());
  server.answers = [json({ total: 2, items: [place(3)], notes: [] }), json({ total: 2, items: [place(4)], notes: [] }), json({ total: 2, items: [place(3)], notes: [place(7)] })];
  await hook.after(() => hook.now.setQuery('lamp'));
  await hook.after(() => t.mock.timers.tick(150));
  await hook.after(() => hook.now.loadMore());
  const answer = hook.now.results?.answer;
  await hook.rerender(1);
  assert.deepEqual([hook.now.results?.items.length, hook.now.results?.notes.length, hook.now.results?.answer], [2, 1, answer]);
});

test('a search that fails can be tried again', async (t) => {
  const { hook, type, wait } = await openSearch(t);
  server.answers = [refused('Internal', 9999, 'Something went wrong.', 500), json({ total: 1, items: [place(3)], notes: [] })];
  await type('lamp');
  await wait(150);
  assert.equal(hook.now.error?.name, 'Internal');
  await hook.after(() => hook.now.retry());
  await wait(150);
  assert.deepEqual([hook.now.error, hook.now.results?.total], [null, 1]);
});

test('opened for the chapters, the panel shows them and not the last search; opened to find, it keeps the words', async (t) => {
  const { useChaptersPanel } = await app.load<typeof import('../src/hooks/useChaptersPanel.ts')>('/src/hooks/useChaptersPanel.ts');
  let isWide = true;
  Object.assign(globalThis, { HTMLElement: class {}, matchMedia: () => ({ matches: isWide, addEventListener: () => {}, removeEventListener: () => {} }) });
  for (const wide of [true, false]) {
    isWide = wide;
    let cleared = 0;
    let wanted = 0;
    const onShowChapters = () => { cleared += 1; };
    const onFind = () => { wanted += 1; };
    const panel = await renderHook(() => useChaptersPanel(true, { onShowChapters, onFind }), undefined);
    t.after(() => panel.unmount());
    await panel.after(() => panel.now.openFind());
    assert.deepEqual([cleared, wanted], [0, 1]);
    await panel.after(() => panel.now.openChapters());
    assert.equal(cleared, 1, wide ? 'in the rail' : 'in the sheet');
  }
});

test('a closed chapters panel gives the focus back without scrolling the page', async (t) => {
  const { useChaptersPanel } = await app.load<typeof import('../src/hooks/useChaptersPanel.ts')>('/src/hooks/useChaptersPanel.ts');
  const focused: unknown[] = [];
  class Opener { isConnected = true; focus(options?: FocusOptions) { focused.push(options); } }
  Object.assign(globalThis, { HTMLElement: Opener, matchMedia: () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }) });
  const { activeElement } = document;
  Object.assign(document, { activeElement: new Opener() });
  t.after(() => Object.assign(document, { activeElement }));
  const panel = await renderHook(() => useChaptersPanel(true, { onShowChapters: () => {}, onFind: () => {} }), undefined);
  t.after(() => panel.unmount());
  await panel.after(() => panel.now.toggleSheet());
  await panel.after(() => panel.now.closeSheet());
  assert.deepEqual(focused, [{ preventScroll: true }], 'its button in the strip stands at the top of the page for a browser, wherever the reader is');
});
