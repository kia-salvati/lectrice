import './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, refused, serve } from './harness/server.ts';
import { withTitlesOf } from '../src/desktop/utils/exportToasts.ts';
import type { AudioExport } from '../src/types/api.ts';
import type { DocumentSummary } from '../src/types/document.ts';
import { nameToSave, pdfOwnName } from '../src/utils/bookName.ts';

const app = await openApp();
after(() => app.close());
const { useBookRename } = await app.load<typeof import('../src/hooks/useBookRename.ts')>('/src/hooks/useBookRename.ts');

const book = (title: string, pdfTitle = '0123456789'): DocumentSummary => ({ id: 'bird-book', title, pdfTitle, sourceFileName: 'birds.pdf', pageCount: 3, sentenceCount: 9, cleanerVersion: 1, addedAt: '', lastOpenedAt: '', listenedAt: null, lastSentenceId: null, reading: null });

test('what is asked for: a name, the PDF\'s own one, or nothing at all', () => {
  assert.equal(nameToSave(book('0123456789'), '  The  Bird Atlas '), 'The Bird Atlas');
  assert.equal(nameToSave(book('The Bird Atlas'), 'The Bird Atlas'), undefined);
  assert.equal(nameToSave(book('0123456789'), '0123456789'), undefined);
  assert.equal(nameToSave(book('The Bird Atlas'), '0123456789'), null, "typing the PDF's own name takes the own one away");
  assert.equal(pdfOwnName(book('The Bird Atlas', ' ')), 'birds.pdf');
  assert.equal(nameToSave(book('', ''), 'birds.pdf'), undefined, 'a PDF without a title goes by its file name');
});

const server = { asked: [] as unknown[], answer: json(book('The Bird Atlas')) };
beforeEach(() => {
  Object.assign(server, { asked: [], answer: json(book('The Bird Atlas')) });
  serve(({ method, url, init }) => {
    assert.equal(`${method} ${url.pathname}`, 'PUT /api/documents/bird-book/title');
    server.asked.push(JSON.parse(String(init.body)));
    return server.answer;
  });
});

const openRename = async (t: TestContext, shown: DocumentSummary) => {
  t.mock.method(console, 'error', () => {});
  const renamed: string[] = [];
  const hook = await renderHook(useBookRename, (saved: DocumentSummary) => { renamed.push(saved.title); });
  t.after(() => hook.unmount());
  await hook.after(() => hook.now.ask(shown));
  return { hook, renamed };
};

test('a new name is saved and shown as the server keeps it', async (t) => {
  const { hook, renamed } = await openRename(t, book('0123456789'));
  await hook.after(() => hook.now.save('The Bird Atlas'));
  assert.deepEqual([server.asked, renamed, hook.now.book], [[{ title: 'The Bird Atlas' }], ['The Bird Atlas'], null]);
});

test("back to the PDF's own name", async (t) => {
  server.answer = json(book('0123456789'));
  const { hook, renamed } = await openRename(t, book('The Bird Atlas'));
  await hook.after(() => hook.now.reset());
  assert.deepEqual([server.asked, renamed], [[{ title: null }], ['0123456789']]);
});

test('the same name closes the question without asking the server', async (t) => {
  const { hook } = await openRename(t, book('The Bird Atlas'));
  await hook.after(() => hook.now.save('The Bird Atlas '));
  assert.deepEqual([server.asked, hook.now.book], [[], null]);
});

test('a refused name keeps the question open and says why; the next try works', async (t) => {
  server.answer = refused('RequestInvalid', 1000, 'The request is not valid.', 400);
  const { hook, renamed } = await openRename(t, book('0123456789'));
  await hook.after(() => hook.now.save('\u200b'));
  assert.deepEqual([hook.now.problem, hook.now.isSaving, renamed], ['This name has no letters that can be seen.', false, []]);
  server.answer = refused('StorageFull', 4004, "There isn't enough free space.", 507);
  await hook.after(() => hook.now.save('The Bird Atlas'));
  assert.equal(hook.now.problem, "The name was not saved. There isn't enough free space. Free some space, then try again.");
  server.answer = json(book('The Bird Atlas'));
  await hook.after(() => hook.now.save('The Bird Atlas'));
  assert.deepEqual([hook.now.book, renamed], [null, ['The Bird Atlas']]);
});

test("an export's card takes the book's new name, and stays the same object without one", () => {
  const job = (id: string, title: string) => ({ id, title }) as AudioExport;
  const shown = [job('a', '0123456789'), job('b', 'Boats')];
  assert.deepEqual(withTitlesOf([job('a', 'The Bird Atlas'), job('b', 'Boats')], shown).map(({ title }) => title), ['The Bird Atlas', 'Boats']);
  assert.equal(withTitlesOf([job('b', 'Boats')], shown), shown);
});
