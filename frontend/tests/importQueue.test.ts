import './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, nothing, refused, serve } from './harness/server.ts';
import type { ImportSource } from '../src/hooks/importQueue.ts';

const MAX_AT_ONCE = 50;

const app = await openApp();
after(() => app.close());
const { addedNewsText } = await app.load<typeof import('../src/utils/importQueueText.ts')>('/src/utils/importQueueText.ts');
const { setOpenDraft } = await app.load<typeof import('../src/hooks/leftNotes.ts')>('/src/hooks/leftNotes.ts');
const { useOpenDialog } = await app.load<typeof import('../src/hooks/openDialogs.ts')>('/src/hooks/openDialogs.ts');
const { useImportQueue } = await app.load<typeof import('../src/hooks/useImportQueue.ts')>('/src/hooks/useImportQueue.ts');

interface Upload { fileName: string; signal: AbortSignal | null | undefined; answer: (answer: ReturnType<typeof json>) => void; }

/** The server's side: every upload waits until the test answers it, and `atOnce` is the most that ever ran together. */
const server = { uploads: [] as Upload[], cancels: 0, open: 0, atOnce: 0 };

beforeEach(() => {
  Object.assign(server, { uploads: [], cancels: 0, open: 0, atOnce: 0 });
  serve(({ method, url, init }) => {
    if (method === 'DELETE' && url.pathname.startsWith('/api/requests/')) {
      server.cancels += 1;
      return nothing;
    }
    assert.equal(`${method} ${url.pathname}`, 'POST /api/documents');
    const fileName = /filename="([^"]+)"/.exec(new TextDecoder().decode(init.body as ArrayBuffer))?.[1] ?? '';
    server.open += 1;
    server.atOnce = Math.max(server.atOnce, server.open);
    init.signal?.addEventListener('abort', () => { server.open -= 1; }, { once: true });
    return new Promise((resolve) => {
      server.uploads.push({ fileName, signal: init.signal, answer: (answer) => {
        server.open -= 1;
        resolve(answer);
      } });
    });
  });
});

const pdf = (name: string, content = name): File => new File([`%PDF-1.7 ${content}`], name, { type: 'application/pdf' });
const text = (name: string): File => new File(['Dear diary'], name, { type: 'text/plain' });
const pdfs = (count: number): File[] => Array.from({ length: count }, (_, at) => pdf(`book-${at + 1}.pdf`));

/** Same name, same book: the server knows a PDF by its bytes. */
const bookOf = (fileName: string) => json({ document: { id: `id of ${fileName}` }, alreadyInLibrary: false });
const NO_TEXT = refused('PdfNoText', 1005, 'This PDF has no selectable text.', 422);

const fromOutside = (id: string): ImportSource => ({ name: `${id}.pdf`, load: () => Promise.resolve({ documentId: id, wasThere: false }) });

/** The same; its book is there when the test says so. */
const slowFromOutside = (id: string): ImportSource & { isIn: () => void } => {
  let isIn = () => {};
  const added = new Promise<void>((resolve) => { isIn = resolve; });
  return { ...fromOutside(id), isIn, load: () => added.then(() => ({ documentId: id, wasThere: false })) };
};

const openPage = async (t: TestContext, { isLibraryShown = true, isBeingRead = false } = {}) => {
  t.mock.method(console, 'error', () => {});
  const opened: string[] = [];
  const added: string[] = [];
  let listens = isBeingRead;
  let bookOnScreen: string | null = null;
  let isInSettings = false;
  const page = (shown: boolean) => ({ isLibraryShown: shown, isInSettings, bookOnScreen, isBeingRead: listens, onOpenBook: (id: string) => { opened.push(id); }, onBookAdded: (id: string) => { added.push(id); } });
  const hook = await renderHook(useImportQueue, page(isLibraryShown));
  t.after(() => hook.unmount());
  const act = (action: (imports: typeof hook.now) => void) => hook.after(() => action(hook.now));
  return {
    get now() { return hook.now; },
    /** "book.pdf 2/5" while it runs, else the phase. */
    get card() {
      const { state } = hook.now;
      return state.phase === 'importing' ? `${state.fileName} ${state.number}/${state.total}` : state.phase;
    },
    opened,
    added,
    act,
    drop: (files: File[], onNothingAdded?: () => void) => act((imports) => imports.addFiles(files, { onNothingAdded })),
    /** The server is done with the running file. */
    finish: (answer = bookOf(server.uploads.at(-1)?.fileName ?? '')) => hook.after(() => server.uploads.at(-1)?.answer(answer)),
    show: (what: 'library' | 'book') => hook.rerender(page(what === 'library')),
    listen: (next: boolean) => {
      listens = next;
      return hook.rerender(page(true));
    },
    settings: (open: boolean) => {
      isInSettings = open;
      return hook.rerender(page(true));
    },
    look: (id: string) => {
      bookOnScreen = id;
      return hook.rerender(page(false));
    },
    get news() { return hook.now.added && [hook.now.added.count, addedNewsText(hook.now.added), hook.now.added.documentId]; },
  };
};

const failures = (page: Awaited<ReturnType<typeof openPage>>) => (page.now.state.phase === 'ended' ? page.now.state.failures.map(({ fileName, error }) => [fileName, error.name]) : null);

test('one PDF: its book opens when it is ready, and the card stays until the page has changed', async (t) => {
  const page = await openPage(t);
  await page.drop([pdf('garden.pdf')]);
  assert.equal(page.card, 'garden.pdf 1/1');
  await page.finish();
  assert.deepEqual(page.opened, ['id of garden.pdf']);
  assert.equal(page.card, 'opening');
  await page.show('book');
  assert.deepEqual([page.card, page.now.card], ['idle', null]);
});

test('several PDFs are read one after the other, the list is read again after each, and none opens', async (t) => {
  const page = await openPage(t);
  await page.drop(pdfs(3));
  for (const at of [1, 2, 3]) {
    assert.equal(page.card, `book-${at}.pdf ${at}/3`);
    assert.equal(server.uploads.length, at);
    await page.finish();
    assert.equal(page.now.libraryVersion, at);
  }
  assert.deepEqual([page.card, page.opened, page.added.length, server.atOnce], ['idle', [], 3, 1]);
});

test('files that are no PDFs, empty or gone are named at the end; the others go on', async (t) => {
  const page = await openPage(t);
  const gone = pdf('gone.pdf');
  gone.slice = () => Object.assign(new Blob(), { text: () => Promise.reject(new DOMException('moved', 'NotFoundError')) });
  await page.drop([text('diary.txt'), pdf('garden.pdf'), new File([], 'empty.pdf', { type: 'application/pdf' }), gone, new File(['no header'], 'fake.pdf', { type: 'application/pdf' })]);
  assert.equal(page.card, 'garden.pdf 2/5');
  await page.finish();
  assert.deepEqual(failures(page), [['diary.txt', 'FileNotPdf'], ['empty.pdf', 'FileEmpty'], ['gone.pdf', 'FileGone'], ['fake.pdf', 'FileNotPdf']]);
  assert.equal(server.uploads.length, 1);
});

test('one that fails in the middle does not stop the rest', async (t) => {
  const page = await openPage(t);
  await page.drop(pdfs(3));
  await page.finish();
  await page.finish(NO_TEXT);
  assert.equal(page.card, 'book-3.pdf 3/3');
  await page.finish();
  assert.deepEqual([failures(page), page.added.length], [[['book-2.pdf', 'PdfNoText']], 2]);
});

test('a single PDF that fails says so and opens nothing; the next one starts clean', async (t) => {
  const page = await openPage(t);
  await page.drop([pdf('scan.pdf')]);
  await page.finish(NO_TEXT);
  assert.deepEqual([failures(page), page.opened], [[['scan.pdf', 'PdfNoText']], []]);
  await page.drop([pdf('garden.pdf')]);
  assert.equal(page.card, 'garden.pdf 1/1');
});

test('the same file twice is one book: it opens like a single one', async (t) => {
  const page = await openPage(t);
  await page.drop([pdf('garden.pdf')]);
  await page.drop([pdf('garden.pdf')]);
  assert.equal(page.card, 'garden.pdf 1/2');
  await page.finish();
  await page.finish();
  assert.deepEqual(page.opened, ['id of garden.pdf']);
});

test('the same file twice among others counts as done and opens nothing', async (t) => {
  const page = await openPage(t);
  await page.drop([pdf('garden.pdf'), pdf('boat.pdf'), pdf('garden.pdf')]);
  for (let at = 0; at < 3; at += 1) await page.finish();
  assert.deepEqual([page.card, page.opened, page.added.length], ['idle', [], 3]);
});

test('skipping cancels the running file on the server and goes on; nothing opens, even with one book left', async (t) => {
  const page = await openPage(t);
  await page.drop(pdfs(2));
  await page.act((imports) => imports.skip());
  assert.equal(server.uploads[0].signal?.aborted, true);
  assert.deepEqual([page.card, server.cancels, server.atOnce], ['book-2.pdf 2/2', 1, 1]);
  await page.finish();
  assert.deepEqual([page.card, page.opened, page.added], ['idle', [], ['id of book-2.pdf']]);
});

test('the next file waits until the server has let go of the skipped one', async (t) => {
  const page = await openPage(t);
  let letGo = () => {};
  const { fetch } = globalThis;
  globalThis.fetch = async (input, init) => {
    if (init?.method === 'DELETE') await new Promise<void>((resolve) => { letGo = resolve; });
    return fetch(input, init);
  };
  await page.drop(pdfs(2));
  await page.act((imports) => imports.skip());
  assert.deepEqual([page.card, server.uploads.length], ['book-2.pdf 2/2', 1]);
  await page.act(letGo);
  assert.equal(server.uploads.length, 2);
});

test('cancelling all stops the running file and the waiting ones; books that are in stay', async (t) => {
  const page = await openPage(t);
  await page.drop(pdfs(4));
  await page.finish();
  await page.act((imports) => imports.cancelAll());
  assert.deepEqual([page.card, server.cancels, server.uploads.length, page.added], ['idle', 1, 2, ['id of book-1.pdf']]);
  assert.equal(page.now.libraryVersion, 2, 'the cancelled one may have been saved in the last moment');
});

test('cancelling all still names what had failed before', async (t) => {
  const page = await openPage(t);
  await page.drop(pdfs(3));
  await page.finish(NO_TEXT);
  await page.act((imports) => imports.cancelAll());
  assert.deepEqual(failures(page), [['book-1.pdf', 'PdfNoText']]);
});

test('the same file can be added again right after a cancel', async (t) => {
  const page = await openPage(t);
  await page.drop([pdf('garden.pdf')]);
  await page.act((imports) => imports.cancelAll());
  await page.drop([pdf('garden.pdf')]);
  await page.finish();
  assert.deepEqual(page.opened, ['id of garden.pdf']);
});

test('the screen an import came from is shown again only when nothing came of it', async (t) => {
  const page = await openPage(t);
  let returns = 0;
  const goBack = () => { returns += 1; };
  await page.drop(pdfs(2), goBack);
  await page.finish();
  await page.act((imports) => imports.cancelAll());
  assert.equal(returns, 0);
  await page.drop(pdfs(2), goBack);
  await page.act((imports) => imports.skip());
  await page.act((imports) => imports.skip());
  assert.equal(returns, 1);
});

test('files added while the queue runs join its end', async (t) => {
  const page = await openPage(t);
  await page.drop([pdf('garden.pdf')]);
  await page.drop([pdf('boat.pdf'), pdf('lamp.pdf')]);
  assert.equal(page.card, 'garden.pdf 1/3');
  await page.finish();
  assert.equal(page.card, 'boat.pdf 2/3');
  await page.finish();
  await page.finish();
  assert.deepEqual(page.opened, []);
});

test('at most 50 files at once; the rest is told, during and after', async (t) => {
  const page = await openPage(t);
  await page.drop(Array.from({ length: MAX_AT_ONCE + 2 }, (_, at) => text(`note-${at}.txt`)));
  const { state } = page.now;
  assert.ok(state.phase === 'ended');
  assert.deepEqual([state.total, state.failures.length, state.leftOut], [MAX_AT_ONCE, MAX_AT_ONCE, 2]);
});

test('a file whose turn never comes is let go of exactly once, and one that had its turn never', async (t) => {
  const page = await openPage(t);
  const letGo: string[] = [];
  const loaded: string[] = [];
  const source = (name: string): ImportSource => ({
    name,
    letGo: () => { letGo.push(name); },
    load: (signal) => {
      loaded.push(name);
      return new Promise((_, reject) => { signal.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError'))); });
    },
  });
  const names = Array.from({ length: MAX_AT_ONCE + 2 }, (_, at) => `file-${at}`);
  await page.act((imports) => imports.add(names.map(source)));
  assert.deepEqual(letGo, ['file-50', 'file-51'], 'over the limit');
  // The second is skipped while the first still has to end.
  await page.act((imports) => {
    imports.skip();
    imports.skip();
  });
  assert.deepEqual([loaded, letGo.slice(2)], [['file-0', 'file-2'], ['file-1']]);
  await page.act((imports) => imports.cancelAll());
  assert.deepEqual([loaded, [...letGo].sort()], [['file-0', 'file-2'], names.filter((name) => !loaded.includes(name)).sort()]);
});

test('files left out before they came here are told, alone, with others and in a running queue', async (t) => {
  const page = await openPage(t);
  const leftOut = () => (page.now.state.phase === 'ended' || page.now.state.phase === 'importing' ? page.now.state.leftOut : null);
  await page.act((imports) => imports.add([], { leftOutBefore: 100 }));
  assert.deepEqual([page.card, leftOut()], ['ended', 100]);
  const book: ImportSource = { name: 'garden.pdf', load: () => Promise.resolve('garden' as Awaited<ReturnType<ImportSource['load']>>) };
  await page.act((imports) => imports.add([book], { leftOutBefore: 3 }));
  assert.deepEqual([page.card, leftOut(), page.opened], ['ended', 3, []], 'one book, but it must not open over the news');
  await page.drop([pdf('boat.pdf')]);
  await page.act((imports) => imports.add([], { leftOutBefore: 2 }));
  assert.deepEqual([page.card, leftOut()], ['boat.pdf 1/1', 2]);
});

test('while a book is open the queue goes on, a card tells about it, and nothing opens', async (t) => {
  const page = await openPage(t);
  await page.drop([pdf('garden.pdf')]);
  await page.show('book');
  assert.equal(page.now.card?.phase, 'importing');
  await page.finish();
  assert.deepEqual([page.now.card, page.opened, page.added], [null, [], ['id of garden.pdf']]);
});

test('while a book is read nothing opens by itself: the new one is told, and only a single one can be opened from there', async (t) => {
  const page = await openPage(t, { isBeingRead: true });
  await page.drop([pdf('garden.pdf')]);
  await page.finish();
  assert.deepEqual([page.opened, page.added, page.card, page.news], [[], ['id of garden.pdf'], 'idle', [1, 'garden.pdf was added', 'id of garden.pdf']]);
  const first = page.now.added!;
  await page.drop(pdfs(2));
  assert.equal(page.news?.[0], 1, 'it stays while the next ones come in');
  await page.finish();
  await page.finish();
  assert.deepEqual([page.opened, page.news], [[], [2, '2 PDFs were added', null]]);
  await page.act((imports) => imports.dismissAdded(first.id));
  assert.equal(page.news?.[0], 2, 'the time of the message before has no say in this one');
  await page.act((imports) => imports.dismissAdded(imports.added!.id));
  assert.equal(page.news, null);
});

test('what counts is the moment the import ends', async (t) => {
  const page = await openPage(t, { isBeingRead: true });
  await page.drop([pdf('garden.pdf')]);
  await page.listen(false);
  await page.finish();
  assert.deepEqual([page.opened, page.news], [['id of garden.pdf'], null]);
  await page.drop([pdf('boat.pdf')]);
  await page.listen(true);
  await page.finish();
  assert.deepEqual([page.opened.length, page.news?.[1]], [1, 'boat.pdf was added']);
});

test('a PDF opened from the file manager is shown at once, also while a book is read', async (t) => {
  const page = await openPage(t, { isBeingRead: true });
  const source = fromOutside('garden');
  await page.act((imports) => imports.add([source], { opens: 'atOnce' }));
  assert.deepEqual([page.opened, page.news], [['garden'], null]);
});

test('a PDF from the file manager is shown as soon as it is in, whatever else is added before or after it', async (t) => {
  const page = await openPage(t);
  const [garden, boat, kite] = ['garden', 'boat', 'kite'].map(slowFromOutside);
  await page.act((imports) => imports.add([garden], { opens: 'atOnce' }));
  await page.act((imports) => imports.add([boat]));
  await page.act(garden.isIn);
  assert.deepEqual([page.opened, page.card, page.news], [['garden'], 'boat.pdf 2/2', null], 'nobody waits for the others');
  await page.act((imports) => imports.add([kite], { opens: 'atOnce' }));
  await page.act(boat.isIn);
  await page.act(kite.isIn);
  assert.deepEqual([page.opened, page.news?.[1]], [['garden', 'kite'], '3 PDFs were added']);
});

test('two double-clicks, one after the other: only the last one is shown', async (t) => {
  const page = await openPage(t);
  const [garden, kite] = ['garden', 'kite'].map(slowFromOutside);
  await page.act((imports) => imports.add([garden], { opens: 'atOnce' }));
  await page.act((imports) => imports.add([kite], { opens: 'atOnce' }));
  await page.act(garden.isIn);
  assert.deepEqual(page.opened, []);
  await page.act(kite.isIn);
  assert.deepEqual([page.opened, page.news?.[1]], [['kite'], '2 PDFs were added']);
});

test('several files that are opened together are only told, also those that no longer fit in', async (t) => {
  const page = await openPage(t, { isLibraryShown: false });
  await page.act((imports) => imports.add([fromOutside('garden'), fromOutside('kite')], { opens: 'atOnce' }));
  assert.deepEqual([page.opened, page.news?.[1]], [[], '2 PDFs were added']);
  await page.act((imports) => imports.add([fromOutside('lamp')], { opens: 'atOnce', leftOutBefore: 3 }));
  assert.deepEqual([page.opened, page.news?.[1]], [[], 'lamp.pdf was added']);
});

test('one that is shown while another fails is not told as well', async (t) => {
  const page = await openPage(t, { isLibraryShown: false });
  const kite = slowFromOutside('kite');
  await page.act((imports) => imports.add([kite], { opens: 'atOnce' }));
  await page.drop([text('diary.txt')]);
  await page.act(kite.isIn);
  assert.deepEqual([page.opened, page.news, failures(page)?.map(([name]) => name)], [['kite'], null, ['diary.txt']]);
});

test('from outside its book is shown on every screen, but not over a question or a note that is being written', async (t) => {
  const page = await openPage(t, { isLibraryShown: false });
  await page.act((imports) => imports.add([fromOutside('garden')], { opens: 'atOnce' }));
  assert.deepEqual(page.opened, ['garden'], 'a book is on the screen');

  const question = await renderHook((kind: 'question' | null) => useOpenDialog(kind), 'question');
  await page.act((imports) => imports.add([fromOutside('kite')], { opens: 'atOnce' }));
  assert.deepEqual([page.opened, page.news], [['garden'], null]);
  await question.rerender(null);
  assert.deepEqual(page.opened, ['garden', 'kite'], 'as soon as it has its answer');
  await question.unmount();

  await page.act(() => setOpenDraft({ isWriting: true, unsaved: () => null, finish: () => Promise.resolve(true) }));
  await page.act((imports) => imports.add([fromOutside('lamp')], { opens: 'atOnce' }));
  await page.act(() => setOpenDraft(null));
  assert.deepEqual([page.opened, page.news?.[1]], [['garden', 'kite'], 'lamp.pdf was added']);
});

test('opened from another book, nothing of it is left for the library to show', async (t) => {
  const page = await openPage(t, { isLibraryShown: false });
  await page.act((imports) => imports.add([fromOutside('garden')], { opens: 'atOnce' }));
  assert.deepEqual([page.opened, page.card], [['garden'], 'idle']);
  await page.show('library');
  assert.equal(page.card, 'idle');
});

test('one that was picked with Ctrl + O opens on every screen, unless a book is read', async (t) => {
  const page = await openPage(t, { isLibraryShown: false });
  const pick = (name: string) => page.act((imports) => imports.addFiles([pdf(name)], { opens: 'whenQuiet' }));
  await pick('garden.pdf');
  await page.finish();
  assert.deepEqual([page.opened, page.news], [['id of garden.pdf'], null]);
  await page.listen(true);
  await pick('boat.pdf');
  await page.finish();
  assert.deepEqual([page.opened.length, page.news?.[1]], [1, 'boat.pdf was added']);
});

test('dropped on the page of a book, it is only told', async (t) => {
  const page = await openPage(t, { isLibraryShown: false });
  await page.drop([pdf('garden.pdf')]);
  await page.finish();
  assert.deepEqual([page.opened, page.news?.[1]], [[], 'garden.pdf was added']);
});

test('nobody is taken away from a question or the settings by a PDF that is ready', async (t) => {
  const page = await openPage(t);
  const question = await renderHook((kind: 'question' | null) => useOpenDialog(kind), 'question');
  await page.drop([pdf('garden.pdf')]);
  await page.finish();
  await question.unmount();
  assert.deepEqual([page.opened, page.news?.[1]], [[], 'garden.pdf was added']);
  await page.settings(true);
  await page.drop([pdf('boat.pdf')]);
  await page.finish();
  assert.deepEqual([page.opened, page.news?.[1]], [[], 'boat.pdf was added']);
  await page.settings(false);
  await page.drop([pdf('kite.pdf')]);
  await page.finish();
  assert.deepEqual(page.opened, ['id of kite.pdf']);
});

test('a PDF that was in the library before is told as that', async (t) => {
  const page = await openPage(t, { isBeingRead: true });
  const knownBook = (fileName: string) => json({ document: { id: `id of ${fileName}` }, alreadyInLibrary: true });
  await page.drop([pdf('garden.pdf')]);
  await page.finish(knownBook('garden.pdf'));
  assert.deepEqual(page.news, [0, 'garden.pdf is already in your library', 'id of garden.pdf']);
  await page.drop(pdfs(3));
  await page.finish(knownBook('book-1.pdf'));
  await page.finish();
  await page.finish();
  assert.deepEqual(page.news, [2, '2 PDFs were added. 1 was in your library already.', null]);
  assert.equal(addedNewsText({ count: 0, known: 2, fileName: '' }), '2 PDFs are already in your library');
});

test('nobody needs a way to the book that is on the screen, nor to those a dismissed report was about', async (t) => {
  const page = await openPage(t, { isBeingRead: true });
  await page.drop([pdf('garden.pdf')]);
  await page.finish();
  await page.look('another');
  assert.equal(page.news?.[0], 1);
  await page.look('id of garden.pdf');
  assert.equal(page.news, null);
  await page.drop(pdfs(2));
  await page.finish(NO_TEXT);
  await page.finish();
  await page.act((imports) => imports.dismissCard());
  assert.equal(page.news, null);
});

test('one that fails among others is told beside those that came in', async (t) => {
  const page = await openPage(t, { isBeingRead: true });
  await page.drop(pdfs(2));
  await page.finish(NO_TEXT);
  await page.finish();
  assert.deepEqual([page.card, page.news], ['ended', [1, 'book-2.pdf was added', 'id of book-2.pdf']]);
});

test('a dismissed card comes back when the queue ends with a failure, and the library shows it once', async (t) => {
  const page = await openPage(t);
  await page.drop(pdfs(3));
  await page.show('book');
  await page.act((imports) => imports.dismissCard());
  await page.finish();
  assert.equal(page.now.card, null);
  await page.finish(NO_TEXT);
  await page.finish();
  assert.equal(page.now.card?.phase, 'ended');
  await page.show('library');
  assert.deepEqual([page.now.card, page.card], [null, 'ended']);
  await page.show('book');
  assert.deepEqual([page.now.card, page.card], [null, 'idle']);
});
