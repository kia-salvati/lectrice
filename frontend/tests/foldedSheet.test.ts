import './harness/browser.ts';
import { newPage } from './harness/tinyDom.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { openApp } from './harness/hooks.ts';
import type { BookSearch } from '../src/hooks/useBookSearch.ts';
import type { ShownPlace } from '../src/hooks/useFoundSteps.ts';

const app = await openApp();
after(() => app.close());
const { ChaptersSheet } = await app.load<typeof import('../src/components/ChaptersPanel/ChaptersSheet.tsx')>('/src/components/ChaptersPanel/ChaptersSheet.tsx');

const SHEET_HEIGHT = 40;
const PLACE: ShownPlace = { answer: 1, index: 0, sentenceId: 0, pageIndex: 1, blockIndex: 0, nthInBlock: 0 };
const nothing = () => {};

test('a place found in the first lines of a book can stand below the folded sheet: the page has that much more room above', async (t) => {
  const article = { style: { marginTop: '' } };
  t.mock.method(document, 'querySelector', (selector: string) => (selector === '[data-text-width]' ? { closest: () => article } : null));
  const root = createRoot(newPage());
  const show = (shown: ShownPlace | null) => act(async () => root.render(createElement(ChaptersSheet, {
    id: 'sheet', bookTitle: 'Kites', toc: [], tree: [], sentenceCount: 0, currentSentenceId: null, location: null, pageLabelOf: String, isModal: false, focusRequest: { count: 1, target: 'chapter' },
    search: { query: 'kite', foldedQuery: 'kite', answeredQuery: 'kite', isAnswered: true, results: { answer: 1, first: 0, total: 1, items: [], notes: [] }, error: null } as unknown as BookSearch,
    steps: { shown, step: nothing, choose: nothing }, bookmarkList: null, foundList: null, backLine: null, onSelect: nothing, onClose: nothing,
  })));
  await show(null);
  assert.equal(article.style.marginTop, '', 'the open list needs none');
  await show(PLACE);
  assert.equal(article.style.marginTop, `${SHEET_HEIGHT}px`);
  await act(async () => root.unmount());
  assert.equal(article.style.marginTop, '');
});
