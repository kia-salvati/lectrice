import './harness/browser.ts';
import { buttonsOn, click, newPage, textsOn } from './harness/tinyDom.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { openApp, renderHook } from './harness/hooks.ts';
import { bookOf } from './harness/playerPage.ts';
import { json, nothing, serve } from './harness/server.ts';
import { createMockDesktopCommands } from './mocks/desktopCommands.ts';
import type { DesktopCommands } from '../src/desktop/commands/types.ts';
import { UNDO_REMOVE_MS } from '../src/desktop/config.ts';
import { removedText } from '../src/desktop/utils/bookRemoval.ts';
import type { DocumentSummary } from '../src/types/document.ts';

const app = await openApp();
after(() => app.close());
const { useBookRemoval } = await app.load<typeof import('../src/desktop/hooks/useBookRemoval.ts')>('/src/desktop/hooks/useBookRemoval.ts');

const FACTS = { freedBytes: 1, hasUnfinishedExport: false, exportFiles: 0, exportBytes: 0 };
const book = (id: string) => ({ id, title: `The ${id}` }) as DocumentSummary;

const openLibrary = async (t: TestContext, shell: Partial<Pick<DesktopCommands, 'bookRemove' | 'bookRestore'>> = {}) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const calls: string[] = [];
  const commands = {
    bookRemovalFacts: async () => FACTS,
    bookRemove: (id: string, deleteExports: boolean) => {
      calls.push(`remove ${id}${deleteExports ? ' with exports' : ''}`);
      return shell.bookRemove?.(id, deleteExports) ?? Promise.resolve();
    },
    bookRestore: (id: string) => {
      calls.push(`restore ${id}`);
      return shell.bookRestore?.(id) ?? Promise.resolve();
    },
    bookPurge: async () => { calls.push('purge'); },
  } as unknown as DesktopCommands;
  const report = (_: string, title: string) => () => { calls.push(`toast ${title}`); };
  const stopHearing = async (id: string) => { calls.push(`stop ${id}`); };
  const hook = await renderHook(() => useBookRemoval(commands, report, stopHearing), undefined);
  t.after(() => hook.unmount());
  const remove = async (id: string, deleteExports = false) => {
    await hook.after(() => hook.now.ask(book(id)));
    await hook.after(() => hook.now.remove(deleteExports));
  };
  return { hook, calls, remove, wait: (ms: number) => hook.after(() => t.mock.timers.tick(ms)), removed: () => hook.now.removed.map(({ documentId }) => documentId) };
};

test('a second book removed within seconds leaves the first its way back', async (t) => {
  const { hook, calls, remove, wait, removed } = await openLibrary(t);
  await remove('kite');
  await wait(UNDO_REMOVE_MS - 1);
  await remove('lamp', true);
  await wait(UNDO_REMOVE_MS - 1);
  assert.deepEqual(removed(), ['kite', 'lamp'], 'both have their time');
  await hook.after(() => hook.now.undo());
  assert.deepEqual(calls, ['stop kite', 'remove kite', 'stop lamp', 'remove lamp with exports', 'restore kite', 'restore lamp'], 'the voice ends before the book goes, and does not come back with it');
  assert.deepEqual([removed(), hook.now.listVersion], [[], 3]);
  await wait(UNDO_REMOVE_MS);
  assert.ok(!calls.includes('purge'), 'nothing is left to delete');
});

test('the books are deleted together when the time is over', async (t) => {
  const { calls, remove, wait, removed } = await openLibrary(t);
  await remove('kite');
  await remove('lamp');
  await wait(UNDO_REMOVE_MS);
  assert.deepEqual([calls.at(-1), removed()], ['purge', []]);
});

test('the time does not run out while another book is being removed', async (t) => {
  let removeLamp = () => {};
  const { hook, calls, remove, wait, removed } = await openLibrary(t, { bookRemove: (id) => (id === 'lamp' ? new Promise((resolve) => { removeLamp = resolve; }) : Promise.resolve()) });
  await remove('kite');
  await remove('lamp');
  await wait(UNDO_REMOVE_MS);
  assert.ok(!calls.includes('purge'), 'it would delete the book that is just being removed');
  await hook.after(() => removeLamp());
  assert.deepEqual(removed(), ['kite', 'lamp']);
});

test('a book whose PDF was added again is back; the other one still has its way back', async (t) => {
  const { hook, calls, remove, removed } = await openLibrary(t);
  await remove('kite');
  await remove('lamp');
  await hook.after(() => hook.now.cameBack('kite'));
  assert.deepEqual(removed(), ['lamp']);
  await hook.after(() => hook.now.undo());
  assert.deepEqual(calls.filter((call) => call.startsWith('restore')), ['restore lamp']);
});

test('a book that cannot be brought back is told; the others are back', async (t) => {
  const { hook, calls, remove, removed } = await openLibrary(t, { bookRestore: (id) => (id === 'kite' ? Promise.reject(new Error('gone')) : Promise.resolve()) });
  await remove('kite');
  await remove('lamp');
  await hook.after(() => hook.now.undo());
  assert.deepEqual([calls.at(-1), removed(), hook.now.listVersion], ["toast Couldn't bring the book back", [], 3]);
});

test('the card names one or two books and counts more', () => {
  assert.equal(removedText(['The Kite']), 'Removed “The Kite”');
  assert.equal(removedText(['The Kite', 'The Lamp']), 'Removed “The Kite” and “The Lamp”');
  assert.equal(removedText(['The Kite', 'The Lamp', 'The Boat']), 'Removed 3 books');
});

/** The whole app with two books in its library, the kite in the player, which plays. */
const openDesktop = async (t: TestContext) => {
  const { DesktopApp } = await app.load<typeof import('../src/desktop/DesktopApp.tsx')>('/src/desktop/DesktopApp.tsx');
  const store = await app.load<typeof import('../src/player/playerStore.ts')>('/src/player/playerStore.ts');
  const row = (id: string) => ({ ...bookOf(id), pdfTitle: `The ${id}`, sentenceCount: 60, addedAt: '2026-12-01T10:00:00Z', lastOpenedAt: '2026-12-20T10:00:00Z', reading: null });
  serve(({ method, url: { pathname } }) => {
    if (pathname === '/api/health') return json({ status: 'ok', speechEngine: 'ready' });
    if (pathname === '/api/voices') return json({ defaultVoiceId: 'heart', voices: [{ id: 'heart', name: 'Heart', language: 'en-US', gender: 'female' }] });
    if (pathname === '/api/documents') return json({ items: [row('kite'), row('lamp')], total: 2 });
    if (pathname.endsWith('/audio')) return { status: 200, body: 'clip' };
    return method === 'GET' ? json({ items: [], total: 0 }) : nothing;
  });
  const shell = createMockDesktopCommands();
  await shell.modelSetupDismiss();
  const page = newPage();
  const root = createRoot(page);
  const settle = (action: () => void) => act(async () => {
    action();
    for (let turn = 0; turn < 10; turn += 1) await new Promise((resolve) => { setImmediate(resolve); });
  });
  t.after(() => settle(() => root.unmount()));
  await settle(() => root.render(createElement(DesktopApp, { commands: shell })));
  await settle(() => { store.listenTo(bookOf('kite')); });
  const press = (name: string) => settle(() => click(buttonsOn(page).find((button) => button.attributes?.get('aria-label') === name || textsOn(button).includes(name))!));
  return {
    pause: () => settle(() => { store.togglePlay(); }),
    /** What the question before the removal of this book says. */
    ask: async (id: string) => {
      await press(`More for “The ${id}”`);
      await press('Remove from library…');
      const texts = textsOn(page);
      await press('Cancel');
      return { isAsked: texts.includes(`Remove “The ${id}”?`), stopsVoice: texts.includes('The voice stops reading it.') };
    },
  };
};

test('the question in the library says that the voice stops, and only of the book that is read', async (t) => {
  const { ask, pause } = await openDesktop(t);
  assert.deepEqual(await ask('kite'), { isAsked: true, stopsVoice: true });
  assert.deepEqual(await ask('lamp'), { isAsked: true, stopsVoice: false });
  await pause();
  assert.deepEqual(await ask('kite'), { isAsked: true, stopsVoice: false });
});
