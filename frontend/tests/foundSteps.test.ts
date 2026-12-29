import './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, nothing, refused, serve } from './harness/server.ts';
import type { Block } from '../src/types/document.ts';
import { MOST_COUNTED, countText, placeNumberText } from '../src/utils/foundText.ts';

const app = await openApp();
after(() => app.close());
const { useBookSearch } = await app.load<typeof import('../src/hooks/useBookSearch.ts')>('/src/hooks/useBookSearch.ts');
const { useFoundSteps } = await app.load<typeof import('../src/hooks/useFoundSteps.ts')>('/src/hooks/useFoundSteps.ts');

const PAGE = 100;
/** Until the next place may be shown. */
const REST_MS = 100;
const SENTENCES_PER_BLOCK = 4;
const NO_BLOCKS: readonly Block[] = [];

/** Every second sentence has the word once; "twice" stands twice in each of them. `held`: answers wait until the test lets them go. */
const server = { total: 0, asked: [] as string[], fails: false, held: null as Promise<void> | null };
beforeEach(() => {
  Object.assign(server, { total: 0, asked: [], fails: false, held: null });
  serve(async ({ url, init }) => {
    if (url.pathname.startsWith('/api/requests/')) return nothing;
    const { query, offset } = JSON.parse(String(init.body)) as { query: string; offset: number };
    server.asked.push(`${query} ${offset}`);
    await server.held;
    if (server.fails) return refused('Internal', 9999, 'Something went wrong.', 500);
    const perSentence = query === 'twice' ? 2 : 1;
    const items = Array.from({ length: Math.max(0, Math.min(PAGE, server.total - offset)) }, (_, at) => ({ sentenceId: 2 * Math.floor((offset + at) / perSentence), pageIndex: 1, before: '', match: query, after: '' }));
    return json({ total: server.total, items, notes: [] });
  });
});

const openFind = async (t: TestContext, total: number, inView: number | null = 0) => {
  server.total = total;
  t.mock.method(console, 'error', () => {});
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const view = { inView, shown: [] as string[] };
  const hook = await renderHook(() => {
    const search = useBookSearch('lamp-book', NO_BLOCKS);
    const steps = useFoundSteps({ search, blockIndexOf: (id) => Math.floor(id / SENTENCES_PER_BLOCK), firstInView: () => view.inView, onShow: ({ index, nthInBlock }) => { view.shown.push(`${index}/${nthInBlock}`); } });
    return { search, steps };
  }, undefined);
  t.after(() => hook.unmount());
  const type = async (query: string) => {
    await hook.after(() => hook.now.search.setQuery(query));
    await hook.after(() => t.mock.timers.tick(150));
  };
  return {
    hook,
    view,
    type,
    step: async (by: 1 | -1) => {
      await hook.after(() => hook.now.steps.step(by));
      await hook.after(() => t.mock.timers.tick(REST_MS));
    },
    find: async (query = 'lamp') => {
      await type(query);
      server.asked = [];
    },
    get at() { return hook.now.steps.shown?.index ?? null; },
    get listed() {
      const { results } = hook.now.search;
      return results && [results.first, results.first + results.items.length];
    },
  };
};

test('nothing found: a step does nothing', async (t) => {
  const find = await openFind(t, 0);
  await find.find();
  await find.step(1);
  await find.step(-1);
  assert.deepEqual([find.at, find.view.shown], [null, []]);
});

test('one place: each step shows it again', async (t) => {
  const find = await openFind(t, 1);
  await find.find();
  await find.step(1);
  await find.step(1);
  await find.step(-1);
  assert.deepEqual([find.at, find.view.shown], [0, ['0/0', '0/0', '0/0']]);
});

test('the first step goes to the first place from the text in view on, and round at the ends', async (t) => {
  const find = await openFind(t, 5, 5);
  await find.find();
  await find.step(1);
  assert.equal(find.at, 3, 'sentence 6');
  await find.step(1);
  await find.step(1);
  assert.equal(find.at, 0, 'round to the first');
  await find.step(-1);
  assert.equal(find.at, 4, 'and back to the last');
});

test('the first step back goes to the place before the text in view; after the last place it goes round', async (t) => {
  const find = await openFind(t, 5, 5);
  await find.find();
  await find.step(-1);
  assert.equal(find.at, 2);
  await find.find('lamps');
  find.view.inView = 9;
  await find.step(1);
  assert.equal(find.at, 0);
  await find.find('lamp');
  find.view.inView = null;
  await find.step(-1);
  assert.equal(find.at, 4);
});

test('250 places: the next page comes when it is needed, and the list grows with it', async (t) => {
  const find = await openFind(t, 250, 196);
  await find.find();
  await find.step(1);
  assert.deepEqual([find.at, server.asked, find.listed], [98, ['lamp 100'], [0, 100]]);
  await find.step(1);
  await find.step(1);
  assert.deepEqual([find.at, find.listed], [100, [0, 200]]);
  assert.deepEqual(server.asked, ['lamp 100'], 'each page is asked for once');
});

test('from the first place back to the last: only its page is loaded, and the list goes on in both directions', async (t) => {
  const find = await openFind(t, 450);
  await find.find();
  await find.step(1);
  server.asked = [];
  await find.step(-1);
  assert.deepEqual([find.at, server.asked, find.listed], [449, ['lamp 400'], [400, 450]]);
  await find.hook.after(() => find.hook.now.search.loadEarlier());
  assert.deepEqual(find.listed, [300, 450]);
  await find.step(1);
  assert.deepEqual([find.at, find.listed], [0, [0, 100]]);
});

test('in a book with thousands of places the first one after the view is found with a few questions', async (t) => {
  const find = await openFind(t, 10_000, 12_345);
  await find.find();
  await find.step(1);
  assert.equal(find.at, 6173);
  assert.ok(server.asked.length <= 8, server.asked.join());
  find.hook.now.steps.choose(0);
  await find.step(-1);
  assert.equal(find.at, MOST_COUNTED - 1, 'where the core stops counting is the end');
});

test('Enter before the answer is there counts, also twice', async (t) => {
  const find = await openFind(t, 250);
  await find.hook.after(() => find.hook.now.search.setQuery('lamp'));
  await find.hook.after(() => find.hook.now.steps.step(1));
  await find.hook.after(() => find.hook.now.steps.step(1));
  assert.equal(find.at, null);
  await find.hook.after(() => t.mock.timers.tick(150));
  assert.deepEqual([find.at, find.view.shown], [1, ['1/1']]);
});

test('steps while a page is on its way: only the last place is shown', async (t) => {
  const find = await openFind(t, 250);
  await find.find();
  let letGo = () => {};
  server.held = new Promise((resolve) => { letGo = resolve; });
  await find.hook.after(() => find.hook.now.steps.choose(150));
  await find.step(1);
  await find.step(1);
  assert.deepEqual(find.view.shown, []);
  await find.hook.after(letGo);
  assert.deepEqual([find.at, find.view.shown], [152, ['152/0']]);
});

test('Enter held down: a place at a time, with a rest for the voice between them', async (t) => {
  const find = await openFind(t, 90);
  await find.find();
  for (let press = 0; press < 5; press += 1) await find.hook.after(() => find.hook.now.steps.step(1));
  assert.deepEqual(find.view.shown, ['0/0']);
  await find.hook.after(() => t.mock.timers.tick(REST_MS));
  assert.deepEqual(find.view.shown, ['0/0', '4/0']);
});

test('a new letter withdraws the step that waits for the old words', async (t) => {
  const find = await openFind(t, 250);
  await find.find();
  await find.step(1);
  let letGo = () => {};
  server.held = new Promise((resolve) => { letGo = resolve; });
  await find.step(-1);
  await find.hook.after(() => find.hook.now.search.setQuery('lamps'));
  await find.step(1);
  server.held = null;
  await find.hook.after(letGo);
  assert.deepEqual(find.view.shown, ['0/0']);
  await find.hook.after(() => t.mock.timers.tick(150));
  assert.deepEqual([find.at, find.view.shown], [0, ['0/0', '0/0']], 'the step for the new words is made');
  assert.equal(find.hook.now.search.answeredQuery, 'lamps');
});

test('the places of one block are counted, also where they begin on the page of places before', async (t) => {
  const find = await openFind(t, 250);
  await find.find('twice');
  for (const index of [2, 3, 4, 101]) {
    await find.hook.after(() => find.hook.now.steps.choose(index));
    await find.hook.after(() => t.mock.timers.tick(REST_MS));
  }
  // A block has two such sentences with two places each.
  assert.deepEqual(find.view.shown, ['2/2', '3/3', '4/0', '101/1']);
});

test('a page that does not come says so, and nothing is shown until the search is tried again', async (t) => {
  const find = await openFind(t, 250);
  await find.find();
  server.fails = true;
  await find.step(-1);
  assert.deepEqual([find.at, find.hook.now.search.error?.name], [null, 'Internal']);
  server.fails = false;
  await find.hook.after(() => find.hook.now.search.retry());
  await find.hook.after(() => t.mock.timers.tick(150));
  await find.step(-1);
  assert.deepEqual([find.at, find.hook.now.search.error], [249, null]);
});

test('words that were put away come back as they were, with the place; others take their place', async (t) => {
  const find = await openFind(t, 250);
  await find.find();
  await find.step(1);
  await find.step(1);
  server.asked = [];
  await find.hook.after(() => find.hook.now.search.putAway());
  assert.deepEqual([find.hook.now.search.query, find.hook.now.search.foldedQuery, find.hook.now.search.answeredQuery], ['', '', '']);
  await find.hook.after(() => find.hook.now.search.bringBack());
  assert.deepEqual([find.hook.now.search.query, find.hook.now.search.answeredQuery, find.at], ['lamp', 'lamp', 1]);
  assert.deepEqual(server.asked, [], 'without another search');
  await find.hook.after(() => find.hook.now.search.putAway());
  await find.type('la');
  assert.deepEqual([find.hook.now.search.query, find.at], ['la', null]);
  await find.type('');
  await find.hook.after(() => find.hook.now.search.bringBack());
  assert.equal(find.hook.now.search.query, '', 'cleared words are gone');
});

test('the words of the number', () => {
  assert.deepEqual([placeNumberText(1, 12), placeNumberText(1233, 1234), placeNumberText(0, 10_000)], ['2 of 12', '1,234 of 1,234', '1 of 9,999+']);
  assert.deepEqual([countText(MOST_COUNTED), countText(MOST_COUNTED + 1)], ['9,999', '9,999+']);
});
