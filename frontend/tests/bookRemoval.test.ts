import './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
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
  const hook = await renderHook(() => useBookRemoval(commands, report), undefined);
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
  assert.deepEqual(calls, ['remove kite', 'remove lamp with exports', 'restore kite', 'restore lamp']);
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
  assert.deepEqual(calls.slice(2), ['restore lamp']);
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
