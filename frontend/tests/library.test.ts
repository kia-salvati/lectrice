import './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, nothing, refused, serve } from './harness/server.ts';
import type { DocumentSummary, OpenedDocument, ReadingProgress, SpokenLength } from '../src/types/document.ts';

const app = await openApp();
after(() => app.close());
const { useLibrary } = await app.load<typeof import('../src/hooks/useLibrary.ts')>('/src/hooks/useLibrary.ts');
const { useLeftBook } = await app.load<typeof import('../src/hooks/useLeftBook.ts')>('/src/hooks/useLeftBook.ts');
const { track } = await app.load<typeof import('../src/hooks/savedPlaces.ts')>('/src/hooks/savedPlaces.ts');
const { createUncountedBooks } = await app.load<typeof import('../src/hooks/uncountedBooks.ts')>('/src/hooks/uncountedBooks.ts');
const store = await app.load<typeof import('../src/player/playerStore.ts')>('/src/player/playerStore.ts');
const { startBook } = await app.load<typeof import('../src/player/startBook.ts')>('/src/player/startBook.ts');
const { bookFacts, bookProgress, booksFoundText, progressTime, progressWord } = await app.load<typeof import('../src/utils/bookProgress.ts')>('/src/utils/bookProgress.ts');

const NOTHING: SpokenLength = { chars: 0, sentenceBreaks: 0, paragraphBreaks: 0, titleBreaks: 0 };
const readingOf = (seconds: number, isFinished = false): ReadingProgress => ({ isFinished, left: { text: { ...NOTHING, chars: seconds * 17.5 }, cues: NOTHING, skipped: { ...NOTHING, chars: 3600 * 17.5 }, footnotes: NOTHING } });
const bookOf = (id: string, more: Partial<DocumentSummary> = {}): DocumentSummary => ({ id, title: id, pdfTitle: id, sourceFileName: `${id}.pdf`, pageCount: 589, sentenceCount: 1000, cleanerVersion: 1, addedAt: '2026-12-01T10:00:00Z', lastOpenedAt: '2026-12-20T10:00:00Z', listenedAt: null, lastSentenceId: null, reading: null, ...more });

const PACE = { pauses: 'natural', rate: 1 } as const;
const TEXT = { skippedBlocks: false, footnotes: false };
const NOW = new Date('2026-12-26T10:00:00Z');
/** What stands in its line. */
const lineOf = (book: DocumentSummary, readAloud = TEXT, rate = 1): [string, string] => {
  const progress = bookProgress(book, readAloud, { ...PACE, rate });
  return [progressWord(progress), bookFacts(book, progressTime(progress), NOW)];
};

test('a line says where a book stands and how long is left, at the speed and with what is read aloud', () => {
  const started = bookOf('a', { lastSentenceId: 459, reading: readingOf(3 * 3600 + 59 * 60) });
  assert.deepEqual(lineOf(started), ['46 %', '589 pages · 4 h left']);
  assert.deepEqual(lineOf(started, TEXT, 2), ['46 %', '589 pages · 2 h left']);
  assert.deepEqual(lineOf(started, { ...TEXT, skippedBlocks: true }), ['46 %', '589 pages · 5 h left']);
  assert.deepEqual(lineOf(bookOf('a', { lastSentenceId: 0, reading: readingOf(2 * 3600 + 13 * 60) })), ['0 %', '589 pages · 2 h 15 min left']);
  assert.deepEqual(lineOf(bookOf('a', { lastSentenceId: 339, pageCount: 18, reading: readingOf(21.5 * 60) })), ['34 %', '18 pages · 22 min left']);
  assert.deepEqual(lineOf(bookOf('a', { lastSentenceId: 997, reading: readingOf(20) })), ['99 %', '589 pages · under a minute left']);
});

test('new, finished, and a book that nobody has counted', () => {
  assert.deepEqual(lineOf(bookOf('a', { reading: readingOf(6 * 3600) })), ['New', '589 pages · about 6 h']);
  assert.deepEqual(lineOf(bookOf('a', { lastSentenceId: 990, reading: readingOf(0, true) })), ['Finished', '589 pages · opened 6 days ago'], 'only silent lines come after it');
  assert.deepEqual(lineOf(bookOf('a')), ['New', '589 pages · opened 6 days ago']);
  assert.deepEqual(lineOf(bookOf('a', { lastSentenceId: 459 })), ['46 %', '589 pages · opened 6 days ago']);
  assert.deepEqual(lineOf(bookOf('a', { lastSentenceId: 999 })), ['Finished', '589 pages · opened 6 days ago']);
  assert.deepEqual(lineOf(bookOf('a', { reading: readingOf(0) })), ['New', '589 pages · opened 6 days ago'], 'nothing to hear in it');
  assert.deepEqual([0, 1, 1200].map(booksFoundText), ['No book found', '1 book found', '1,200 books found']);
});

interface Asked { method: string; path: string; query: string; body: string; }
const server = { asked: [] as Asked[], answer: (_asked: Asked): ReturnType<typeof json> | Promise<ReturnType<typeof json>> => nothing };
const page = (books: DocumentSummary[], total = books.length) => json({ items: books, total, limit: 20, offset: 0 });
beforeEach(() => {
  server.asked = [];
  serve(({ method, url, init }) => {
    const asked = { method, path: url.pathname, query: url.search, body: String(init.body ?? '') };
    server.asked.push(asked);
    return server.answer(asked);
  });
});
const askedFor = (path: string) => server.asked.filter((asked) => asked.path === path);
const typingPause = () => new Promise((resolve) => { setTimeout(resolve, 200); });

const openLibrary = async (t: TestContext) => {
  const library = await renderHook(useLibrary, 0);
  t.after(() => library.unmount());
  return {
    get now() { return library.now; },
    get shown() { return (library.now.finder.found ?? library.now.all).books.map(({ id }) => id); },
    act: (action: (now: typeof library.now) => void) => library.after(() => action(library.now)),
    read: (version: number) => library.rerender(version),
    find: async (words: string) => {
      await library.after(() => library.now.finder.setQuery(words));
      await typingPause();
      await library.after(() => {});
    },
  };
};

test('finding a book: the words are sent once and never in an address, and the list of before stays until the answer', async (t) => {
  let release = () => {};
  server.answer = ({ path }) => {
    if (path === '/api/documents/find') return new Promise((resolve) => { release = () => resolve(page([bookOf('harbour')])); });
    return path === '/api/documents' ? page([bookOf('kite'), bookOf('harbour')]) : json({ items: [] });
  };
  const library = await openLibrary(t);
  await library.act(({ finder }) => finder.setQuery('H'));
  await library.act(({ finder }) => finder.setQuery('Harb '));
  await library.find('Harbour ');
  assert.deepEqual(askedFor('/api/documents/find').map(({ method, query, body }) => [method, query, JSON.parse(body)]), [['POST', '', { query: 'Harbour', limit: 20, offset: 0 }]]);
  assert.deepEqual(library.shown, ['kite', 'harbour']);
  await library.act(() => release());
  assert.deepEqual(library.shown, ['harbour']);
  await library.act(({ finder }) => finder.setQuery(''));
  assert.deepEqual(library.shown, ['kite', 'harbour'], 'at once, without asking');
  await library.find('   ');
  assert.equal(library.now.finder.found, null, 'spaces alone look for nothing');
});

test('the search before is cancelled on the server, too', async (t) => {
  const answers: (() => void)[] = [];
  server.answer = ({ path, method, body }) => {
    if (method === 'DELETE') return nothing;
    if (path !== '/api/documents/find') return page([]);
    return new Promise((resolve) => { answers.push(() => resolve(page([bookOf(JSON.parse(body).query)]))); });
  };
  const library = await openLibrary(t);
  await library.find('kite');
  await library.find('lamp');
  assert.equal(server.asked.filter(({ method, path }) => method === 'DELETE' && path.startsWith('/api/requests/')).length, 1);
  await library.act(() => answers.forEach((answer) => answer()));
  assert.deepEqual(library.shown, ['lamp']);
});

test('a list that is searched goes on with "Show more", is read again, and keeps new names', async (t) => {
  const found = Array.from({ length: 45 }, (_, at) => bookOf(`diary-${at}`));
  server.answer = ({ path, body, query }) => {
    if (path === '/api/documents/damaged') return json({ items: [] });
    const { limit, offset } = path === '/api/documents/find' ? JSON.parse(body) : Object.fromEntries(new URLSearchParams(query));
    return page(found.slice(Number(offset), Number(offset) + Number(limit)), found.length);
  };
  const library = await openLibrary(t);
  await library.find('diary');
  await library.act(({ finder }) => finder.found?.loadMore());
  assert.deepEqual([library.shown.length, new Set(library.shown).size], [40, 40]);
  await library.read(1);
  assert.equal(library.shown.length, 40, 'as long as it was');
  await library.act(({ replaceBook }) => replaceBook(bookOf('diary-3', { title: 'Letters' })));
  assert.equal(library.now.finder.found?.books[3].title, 'Letters');
  assert.equal(library.now.all.books[3].title, 'Letters');
});

test('"Show more" after a book from further down was opened: it stands first, and none is there twice or missing', async (t) => {
  let onServer = Array.from({ length: 130 }, (_, at) => bookOf(`diary-${at}`));
  server.answer = ({ path, query }) => {
    if (path === '/api/documents/damaged') return json({ items: [] });
    const { limit, offset } = Object.fromEntries(new URLSearchParams(query));
    return page(onServer.slice(Number(offset), Number(offset) + Number(limit)), onServer.length);
  };
  const library = await openLibrary(t);
  const open = (at: number) => { onServer = [bookOf(`diary-${at}`), ...onServer.filter(({ id }) => id !== `diary-${at}`)]; };
  const showMore = () => library.act(({ all }) => all.loadMore());
  await showMore();
  assert.equal(server.asked.filter(({ path }) => path === '/api/documents').length, 2, 'nothing moved: one request for each part');
  open(5);
  await showMore();
  assert.deepEqual(library.shown, Array.from({ length: 60 }, (_, at) => `diary-${at}`), 'one that is shown already stays where it is');
  open(100);
  open(120);
  await showMore();
  assert.deepEqual(library.shown.slice(0, 4), ['diary-120', 'diary-100', 'diary-0', 'diary-1']);
  while (library.shown.length < 130) await showMore();
  assert.deepEqual([library.shown.length, new Set(library.shown).size, library.now.all.total], [130, 130, 130]);
});

for (const change of ['came in', 'was removed']) {
  test(`"Show more" pressed while the list is read again because a book ${change}: none is there twice or missing`, async (t) => {
    let onServer = Array.from({ length: 60 }, (_, at) => bookOf(`diary-${at}`));
    let held: Promise<void> | null = null;
    server.answer = async ({ path, query }) => {
      if (path === '/api/documents/damaged') return json({ items: [] });
      const { limit, offset } = Object.fromEntries(new URLSearchParams(query));
      const answer = page(onServer.slice(Number(offset), Number(offset) + Number(limit)), onServer.length);
      const wait = held;
      held = null;
      await wait;
      return answer;
    };
    const library = await openLibrary(t);
    onServer = change === 'came in' ? [bookOf('new'), ...onServer] : onServer.slice(1);
    let release = () => {};
    held = new Promise((resolve) => { release = resolve; });
    await library.read(1);
    await library.act(({ all }) => {
      all.loadMore();
      release();
    });
    // As long as whichever answer came last made it.
    assert.deepEqual(library.shown, onServer.slice(0, library.shown.length).map(({ id }) => id));
    assert.ok(library.shown.length >= 20);
  });
}

test('a search that fails says so, and can be tried again', async (t) => {
  t.mock.method(console, 'error', () => {});
  let works = false;
  server.answer = ({ path }) => (path === '/api/documents/find' && !works ? refused('StorageFailed', 9001, 'The disk does not answer.', 500) : page([bookOf('kite')]));
  const library = await openLibrary(t);
  await library.find('kite');
  assert.equal(library.now.finder.found?.status, 'failed');
  works = true;
  await library.act(({ finder }) => finder.found?.reload());
  assert.deepEqual([library.now.finder.found?.status, library.shown], ['ready', ['kite']]);
});

/** Nothing was asked for in the last 50 turns of the event loop, however slow the machine is. */
const isQuiet = async () => {
  for (let turns = 0, asked = -1; turns < 50; turns += 1) {
    if (asked !== server.asked.length) turns = 0;
    asked = server.asked.length;
    await new Promise((resolve) => { setImmediate(resolve); });
  }
};

test('300 books that nobody has counted are counted one after the other, each once, and no more when the library is left', async () => {
  let open = 0;
  let most = 0;
  server.answer = async ({ path }) => {
    open += 1;
    most = Math.max(most, open);
    await new Promise((resolve) => { setImmediate(resolve); });
    open -= 1;
    const id = path.split('/')[3];
    return json({ ...bookOf(id, { reading: id === 'old-7' ? null : readingOf(60) }), isOutdated: false });
  };
  const counted: string[] = [];
  const books = createUncountedBooks(({ id }) => {
    counted.push(id);
    if (counted.length === 150) books.close();
  });
  for (let at = 0; at < 600; at += 1) books.want(`old-${at % 300}`);
  await isQuiet();
  assert.deepEqual([most, counted.length, server.asked.length], [1, 150, 151], 'the one without numbers was asked for, too');

  const later = createUncountedBooks(({ id }) => counted.push(id));
  for (let at = 0; at < 300; at += 1) later.want(`old-${at}`);
  await isQuiet();
  later.close();
  assert.deepEqual([most, counted.length, new Set(counted).size, server.asked.length], [1, 299, 299, 300], 'the next time only those that are left');
});

test('the list learns where the book before stands, once its place has arrived', async (t) => {
  server.answer = () => json({ ...bookOf('kite', { lastSentenceId: 7 }), isOutdated: false });
  const told: DocumentSummary[] = [];
  const onRead = (book: DocumentSummary) => told.push(book);
  const list = await renderHook(({ id }: { id: string | null }) => useLeftBook(id, onRead), { id: 'kite' as string | null });
  t.after(() => list.unmount());
  let arrived = () => {};
  void track(new Promise<void>((resolve) => { arrived = resolve; }));
  await list.rerender({ id: 'lamp' });
  assert.equal(server.asked.length, 0, 'not before that');
  await list.after(() => arrived());
  assert.deepEqual(told.map(({ id, lastSentenceId }) => [id, lastSentenceId]), [['kite', 7]]);
});

const textOf = (id: string, lastSentenceId: number | null = null): OpenedDocument => ({ id, title: id, sourceFileName: `${id}.pdf`, pageCount: 1, cleanerVersion: 1, pages: [], toc: [], blocks: [], lastSentenceId, listenedAt: '2026-12-20T10:00:00Z' });

/** Books that are asked for from the library; the test says when their text is there. */
const openPlayer = async (t: TestContext) => {
  t.mock.method(console, 'error', () => {});
  const texts = new Map<string, (answer: ReturnType<typeof json>) => void>();
  const outdated = new Set<string>();
  server.answer = ({ method, path }) => {
    const [, , , id, what] = path.split('/');
    if (method === 'DELETE') return nothing;
    if (what === 'summary' && !outdated.has(id)) return json({ ...bookOf(id), isOutdated: false });
    if (what === 'summary') return new Promise((resolve) => { texts.set(`about ${id}`, resolve); });
    return new Promise((resolve) => { texts.set(id, resolve); });
  };
  const player = await renderHook(() => ({
    heard: store.usePlayer(({ heard }) => heard),
    coming: store.usePlayer(({ coming }) => coming),
  }), {});
  t.after(async () => {
    await player.after(() => {
      store.dropComing();
      for (const id of store.booksAtHand()) void store.stopHearing(id);
    });
    await player.unmount();
  });
  return {
    get heard() { return player.now.heard && [player.now.heard.document.id, player.now.heard.start !== null]; },
    get document() { return player.now.heard?.document; },
    get coming() { return player.now.coming && [player.now.coming.documentId, player.now.coming.phase]; },
    outdated,
    press: (documentId: string, isFinished = false) => player.after(() => startBook({ documentId, isFinished })),
    arrives: (id: string, answer = json(textOf(id, 5))) => player.after(() => texts.get(id)?.(answer)),
    act: (action: () => void) => player.after(action),
  };
};
const cancels = () => server.asked.filter(({ method }) => method === 'DELETE').length;

test('▶ at a book: its text is fetched, and then it is heard from its place', async (t) => {
  const player = await openPlayer(t);
  await player.press('kite');
  assert.deepEqual([player.heard, player.coming], [null, ['kite', 'opening']]);
  await player.arrives('kite');
  assert.deepEqual([player.heard, player.document?.lastSentenceId, player.coming], [['kite', true], 5, null]);
});

test('the book before is read on until the next one is there, and the last press counts', async (t) => {
  const player = await openPlayer(t);
  await player.act(() => { store.listenTo(textOf('boat')); });
  await player.press('kite');
  await player.press('lamp');
  assert.deepEqual([player.heard, player.coming, cancels()], [['boat', true], ['lamp', 'opening'], 1]);
  await player.arrives('kite');
  assert.deepEqual(player.heard, ['boat', true], 'a book nobody waits for any more');
  await player.arrives('lamp');
  assert.deepEqual(player.heard, ['lamp', true]);
});

test('whatever is listened to meanwhile takes its place, a removed book, too; the press can be taken back', async (t) => {
  const player = await openPlayer(t);
  await player.press('kite');
  await player.act(() => { store.listenTo(textOf('boat')); });
  assert.deepEqual([player.heard, player.coming, cancels()], [['boat', true], null, 1]);
  await player.press('kite');
  await player.act(() => { void store.stopHearing('kite'); });
  assert.deepEqual([player.heard, player.coming, cancels()], [['boat', true], null, 2]);
  await player.press('kite');
  await player.act(() => store.dropComing());
  await player.arrives('kite');
  assert.deepEqual([player.heard, player.coming, cancels()], [['boat', true], null, 3]);
});

test('a look at another book changes nothing about the one that was asked for', async (t) => {
  const player = await openPlayer(t);
  await player.press('kite');
  await player.act(() => { store.showBook(textOf('boat')); });
  assert.deepEqual([player.heard, player.coming], [['boat', false], ['kite', 'opening']]);
  await player.arrives('kite');
  assert.deepEqual(player.heard, ['kite', true]);
});

test('a finished book begins with its first sentence', async (t) => {
  const player = await openPlayer(t);
  await player.press('kite', true);
  await player.arrives('kite');
  assert.deepEqual([player.heard, player.document?.lastSentenceId, player.document?.listenedAt], [['kite', true], null, null]);
});

test('an old book says that it is cleaned again; one that is damaged says so until something else is heard', async (t) => {
  const player = await openPlayer(t);
  player.outdated.add('kite');
  const isOld = json({ ...bookOf('kite'), isOutdated: true });
  await player.press('kite');
  await player.arrives('about kite', isOld);
  assert.deepEqual(player.coming, ['kite', 'updating']);
  await player.arrives('kite', refused('DocumentDamaged', 1106, "This book's data is damaged.", 409));
  assert.deepEqual([player.heard, player.coming, cancels()], [null, ['kite', 'failed'], 0]);
  await player.press('kite');
  await player.arrives('kite', refused('DocumentDamaged', 1106, "This book's data is damaged.", 409));
  await player.arrives('about kite', isOld);
  assert.deepEqual(player.coming, ['kite', 'failed'], 'an answer that comes too late');
  await player.press('lamp');
  await player.arrives('lamp');
  assert.deepEqual([player.heard, player.coming], [['lamp', true], null]);
});

/** The core's cases (`reading_length.rs`): the mock's rows must say the same. */
test('the mock: a book that ends in a listing is finished at "Code example." and at its last line, not in the middle', async () => {
  const { documents, withReading } = await app.load<typeof import('../src/api/mock/library.ts')>('/src/api/mock/library.ts');
  const said = (id: number) => ({ id, text: `Sentence ${id}.`, pageIndex: 1 });
  documents.set('listing', { ...textOf('listing'), blocks: [
    { id: 0, kind: 'paragraph', pageIndex: 1, sentences: [said(0), said(1)] },
    { id: 1, kind: 'code', pageIndex: 1, cue: { ...said(2), text: 'Code example.' }, sentences: [said(3), said(4)] },
  ] });
  const isFinishedAt = (lastSentenceId: number | null) => withReading({ ...bookOf('listing'), lastSentenceId }).reading?.isFinished;
  assert.deepEqual([null, 0, 1, 2, 3, 4].map(isFinishedAt), [false, false, false, true, false, true]);
});
