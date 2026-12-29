import './harness/browser.ts';
import { newPage } from './harness/tinyDom.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { act, createElement, useLayoutEffect } from 'react';
import type { ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { openApp } from './harness/hooks.ts';
import type { BookSearch } from '../src/hooks/useBookSearch.ts';

const app = await openApp();
after(() => app.close());
const { useGoesAfter } = await app.load<typeof import('../src/hooks/useGoesAfter.ts')>('/src/hooks/useGoesAfter.ts');
const { useNews } = await app.load<typeof import('../src/player/useNews.ts')>('/src/player/useNews.ts');
const { useBackOffer } = await app.load<typeof import('../src/pages/ReaderPage/useBackOffer.ts')>('/src/pages/ReaderPage/useBackOffer.ts');
const store = await app.load<typeof import('../src/player/playerStore.ts')>('/src/player/playerStore.ts');
const { ViewerDialog } = await app.load<typeof import('../src/components/ViewerDialog/ViewerDialog.tsx')>('/src/components/ViewerDialog/ViewerDialog.tsx');
const { ModalDialog } = await app.load<typeof import('../src/components/ModalDialog/ModalDialog.tsx')>('/src/components/ModalDialog/ModalDialog.tsx');
const { ChaptersSheet } = await app.load<typeof import('../src/components/ChaptersPanel/ChaptersSheet.tsx')>('/src/components/ChaptersPanel/ChaptersSheet.tsx');

const nothing = () => {};
const EMPTY = { onClose: nothing, children: null };
const chapters = (isModal: boolean) => createElement(ChaptersSheet, {
  id: 'sheet', bookTitle: 'Kites', toc: [], tree: [], sentenceCount: 0, currentSentenceId: null, location: null, pageLabelOf: String, isModal, focusRequest: { count: 1, target: 'chapter' },
  search: { query: '', foldedQuery: '', isAnswered: false } as BookSearch, steps: { shown: null, step: nothing, choose: nothing }, bookmarkList: null, foundList: null, backLine: null, onSelect: nothing, onClose: nothing,
});

/** `card`: "garden.pdf was added · Open", in the corner. `pill`: what the player tells above the pill, and the way back after a jump. */
const COVERS: { what: string; over: ReactNode; stay: { card: boolean; pill: boolean } }[] = [
  { what: 'nothing', over: null, stay: { card: false, pill: false } },
  { what: 'a question', over: createElement(ModalDialog, { title: 'Remove?', ...EMPTY }), stay: { card: true, pill: true } },
  { what: 'a page or a figure of the PDF', over: createElement(ViewerDialog, { label: 'Page 3', ...EMPTY }), stay: { card: true, pill: true } },
  { what: 'the chapters sheet, which stands on the pill', over: chapters(false), stay: { card: false, pill: true } },
  { what: 'the chapters sheet of a narrow window', over: chapters(true), stay: { card: true, pill: true } },
];

const LONGEST_MS = 10_000;

const openMessages = async (t: TestContext) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let clock = 0;
  t.mock.method(performance, 'now', () => clock);
  const root = createRoot(newPage());
  t.after(() => act(async () => root.unmount()));
  const there = { card: true, message: true, back: true };
  const Messages = () => {
    useGoesAfter(1, LONGEST_MS, false, () => { there.card = false; });
    useNews();
    const message = store.usePlayer((player) => player.message !== null);
    const { isShown: back } = useBackOffer({ backTo: 5, finished: 0, arrival: 1 }, 'p. 37');
    useLayoutEffect(() => { Object.assign(there, { message, back }); });
    return null;
  };
  store.tellMessage('sentenceLeftOut');
  return {
    there,
    put: (over: ReactNode) => act(async () => root.render(createElement('div', null, over, createElement(Messages)))),
    wait: (ms: number) => act(async () => {
      clock += ms;
      t.mock.timers.tick(ms);
    }),
  };
};

for (const { what, over, stay } of COVERS) {
  test(`messages under ${what}: ${stay.pill ? 'the time of those that are hidden stands still' : 'they go'}`, async (t) => {
    const page = await openMessages(t);
    await page.put(over);
    await page.wait(LONGEST_MS);
    assert.deepEqual(page.there, { card: stay.card, message: stay.pill, back: stay.pill });
    await page.put(null);
    assert.deepEqual(page.there, { card: stay.card, message: stay.pill, back: stay.pill }, 'seen again');
    await page.wait(LONGEST_MS);
    assert.deepEqual(page.there, { card: false, message: false, back: false });
  });
}
