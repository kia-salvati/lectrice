import './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, refused, serve } from './harness/server.ts';
import { ERROR_CODES } from '../src/config/errorRegistry.ts';
import type { DamagedBook } from '../src/types/document.ts';
import { damagedBooksText, repairText } from '../src/utils/damagedBookText.ts';
import type { DesktopCommands } from '../src/desktop/commands/types.ts';
import { waitingBooksText } from '../src/utils/waitingBooksText.ts';

const app = await openApp();
after(() => app.close());
const { useLibrary } = await app.load<typeof import('../src/hooks/useLibrary.ts')>('/src/hooks/useLibrary.ts');
const { useWaitingBooks } = await app.load<typeof import('../src/desktop/hooks/useWaitingBooks.ts')>('/src/desktop/hooks/useWaitingBooks.ts');

const BIRDS: DamagedBook = { id: 'bird-book', title: 'The Bird Atlas', sourceFileName: 'bird-atlas.pdf' };
const NAMELESS: DamagedBook = { id: 'some-book', title: null, sourceFileName: null };
const named = (title: string): DamagedBook => ({ ...NAMELESS, title });

const server = { damaged: json({ items: [] as DamagedBook[] }) };
beforeEach(() => {
  serve(({ url }) => (url.pathname === '/api/documents/damaged' ? server.damaged : json({ items: [], total: 0, limit: 20, offset: 0 })));
});

test('the line names the book and its file, as far as they are known, and says what helps', () => {
  assert.equal(damagedBooksText([BIRDS]), `The saved data of “The Bird Atlas” (bird-atlas.pdf) is damaged. ${repairText(1)}`);
  assert.match(damagedBooksText([{ ...BIRDS, title: null }]), /^The saved data of “bird-atlas\.pdf” is damaged\. Add its PDF again to repair it\./);
  assert.match(damagedBooksText([{ ...BIRDS, title: 'bird-atlas' }]), /of “bird-atlas” is damaged/, 'not the same name twice');
  assert.match(damagedBooksText([{ ...BIRDS, title: ' ', sourceFileName: null }]), /^The saved data of one book is damaged\./);
});

test('several books share one line, however many they are', () => {
  assert.equal(damagedBooksText([BIRDS, named('Boats')]), `The saved data of “The Bird Atlas” (bird-atlas.pdf) and “Boats” is damaged. ${repairText(2)}`);
  assert.match(damagedBooksText([NAMELESS, named('Boats')]), /of “Boats” and 1 more is damaged/);
  assert.match(damagedBooksText([NAMELESS, NAMELESS]), /of 2 books is damaged/);
  assert.match(damagedBooksText(['A', 'B', 'C', 'D', 'E'].map(named)), /of “A”, “B”, “C”, and 2 more is damaged/);
});

test('the library asks for damaged books with the list, and again when a book came in', async () => {
  server.damaged = json({ items: [BIRDS] });
  const library = await renderHook(useLibrary, 0);
  assert.deepEqual([library.now.recentStatus, library.now.damaged], ['ready', [BIRDS]]);

  server.damaged = json({ items: [] });
  await library.rerender(1);
  assert.deepEqual(library.now.damaged, [], 'repaired');
  await library.unmount();
});

test('a core that can not say it costs only the line', async (t) => {
  const warn = t.mock.method(console, 'warn', () => {});
  server.damaged = refused('DocumentNotFound', ERROR_CODES.DocumentNotFound, 'Document not found.', 404);
  const library = await renderHook(useLibrary, 0);
  assert.deepEqual([library.now.recentStatus, library.now.damaged, warn.mock.callCount()], ['ready', [], 1]);
  await library.unmount();
});

test('the waiting books are asked for again when a book came in, and a shell that cannot tell changes nothing', async (t) => {
  t.mock.method(console, 'warn', () => {});
  const answers = [async () => 3, async () => 2, () => Promise.reject(new Error('no such command'))];
  const commands = { backupWaiting: () => answers.shift()!() } as unknown as DesktopCommands;
  const hook = await renderHook((version: number) => useWaitingBooks(commands, version), 0);
  t.after(() => hook.unmount());
  assert.equal(hook.now, 3);
  await hook.rerender(1);
  assert.equal(hook.now, 2);
  await hook.rerender(2);
  assert.equal(hook.now, 2);
  assert.match(waitingBooksText(1), /^1 book from a backup waits for its PDF\./);
  assert.match(waitingBooksText(1200), /^1,200 books from a backup wait for their PDFs\./);
});
