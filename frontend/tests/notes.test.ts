import { sessionValues } from './harness/browser.ts';
import { readFileSync } from 'node:fs';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, nothing, refused, serve } from './harness/server.ts';
import type { DesktopCommands } from '../src/desktop/commands/types.ts';
import type { Bookmark } from '../src/types/api.ts';
import type { Block } from '../src/types/document.ts';
import { pressAnswer } from '../src/utils/bookmarkPress.ts';
import type { PressAnswer } from '../src/utils/bookmarkPress.ts';
import type { SignState } from '../src/utils/bookmarkText.ts';
import { MAX_NOTE_LENGTH, fitNote, noteLength, noteToKeep, roomLeftText } from '../src/utils/noteText.ts';

const app = await openApp();
after(() => app.close());
/** The one text of all these books. */
const NO_TEXT: Block[] = [];
const { useBookmarks } = await app.load<typeof import('../src/hooks/useBookmarks.ts')>('/src/hooks/useBookmarks.ts');
const { useNoteCard } = await app.load<typeof import('../src/hooks/useNoteCard.ts')>('/src/hooks/useNoteCard.ts');
const { finishWriting, keepLeftNote, retryLeftNote, startLeftNotes, takeLeftNote, useLeftNotes } = await app.load<typeof import('../src/hooks/leftNotes.ts')>('/src/hooks/leftNotes.ts');

interface PressCase { name: string; sentence: SignState; card: 'open' | 'closed'; does: PressAnswer; }
const presses = JSON.parse(readFileSync(new URL('../../shared-cases/bookmark-press.json', import.meta.url), 'utf8')) as { cases: PressCase[] };
for (const { name, sentence, card, does } of presses.cases) {
  test(`a press on the bookmark: ${name}`, () => assert.equal(pressAnswer(sentence, card === 'open'), does));
}

test('a note has room for 1,000 characters, an emoji is not cut in half, and the count shows from 900 on', () => {
  assert.equal(noteLength('a👩‍🚀'), 4);
  assert.deepEqual([roomLeftText('a'.repeat(899)), roomLeftText('a'.repeat(900)), roomLeftText('😀'.repeat(999))], [null, '100 characters left', '1 character left']);
  assert.match(roomLeftText('a'.repeat(1000)) ?? '', /^No room left.*1,000/);
  const full = 'a'.repeat(MAX_NOTE_LENGTH);
  assert.deepEqual(fitNote(full, 5), { text: full, caret: 5 });
  // Typed or pasted in the middle of a full note: it is this that goes, not the end of the note.
  assert.deepEqual(fitNote(`${'a'.repeat(500)}xyz${'b'.repeat(500)}`, 503), { text: 'a'.repeat(500) + 'b'.repeat(500), caret: 500 });
  const pasted = fitNote(`${'a'.repeat(990)}${'😀'.repeat(20)}`, 1030);
  assert.equal(pasted.text, `${'a'.repeat(990)}${'😀'.repeat(10)}`);
  assert.deepEqual([noteToKeep(' \n '), noteToKeep(' a\n')], ['', ' a\n']);
  assert.equal(noteToKeep('a\ud83db😀'), 'ab😀', 'half an emoji would be refused, and the note with it');
});

type Answer = ReturnType<typeof json>;
const FULL = refused('StorageFull', 4004, "There isn't enough free space.", 507);
const CREATED = '2026-12-20T18:00:00Z';

const server = { calls: [] as string[], kept: new Map<number, Bookmark>(), refusal: null as Answer | null, listRefusal: null as Answer | null, waits: null as Promise<void> | null };
const keep = (...bookmarks: [number, string?][]) => bookmarks.forEach(([sentenceId, note]) => server.kept.set(sentenceId, { sentenceId, createdAt: CREATED, ...(note ? { note } : {}) }));

beforeEach(() => {
  Object.assign(server, { calls: [], kept: new Map(), refusal: null, listRefusal: null, waits: null });
  serve(async ({ method, url, init }) => {
    const [, book, sentence] = /^\/api\/documents\/([^/]+)\/bookmarks(?:\/(\d+))?$/.exec(url.pathname) ?? [];
    assert.ok(book, url.pathname);
    if (method === 'GET') return server.listRefusal ?? json({ items: [...server.kept.values()].sort((a, b) => a.sentenceId - b.sentenceId) });
    const sentenceId = Number(sentence);
    const { note = null } = init.body ? JSON.parse(String(init.body)) as { note: string | null } : {};
    server.calls.push(`${method} ${sentenceId}${method === 'PUT' ? ` ${JSON.stringify(note)}` : ''}`);
    await server.waits;
    if (server.refusal) return server.refusal;
    if (method === 'DELETE') {
      server.kept.delete(sentenceId);
      return nothing;
    }
    // As the core does: `null` only marks the sentence.
    if (note !== null || !server.kept.has(sentenceId)) keep([sentenceId, note?.trim() || undefined]);
    return json(server.kept.get(sentenceId));
  });
});

const openBook = async (t: TestContext, documentId = 'lamp-book') => {
  t.mock.method(console, 'error', () => {});
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const hook = await renderHook((id: string) => {
    const bookmarks = useBookmarks(id, NO_TEXT);
    return { bookmarks, notes: useNoteCard(id, NO_TEXT, bookmarks), left: useLeftNotes() };
  }, documentId);
  t.after(async () => {
    await hook.unmount();
    await hook.after(() => hook.now.left.forEach(takeLeftNote));
  });
  const act = (action: (now: typeof hook.now) => void) => hook.after(() => action(hook.now));
  return {
    get now() { return hook.now; },
    get items() { return hook.now.bookmarks.items.map(({ sentenceId, note }) => (note === undefined ? sentenceId : `${sentenceId} ${note}`)); },
    get card() { return hook.now.notes.card; },
    get message() { return hook.now.notes.message; },
    act,
    press: (sentenceId: number) => act(({ notes }) => notes.press(sentenceId)),
    write: (text: string) => act(({ notes }) => notes.write(text)),
    close: () => act(({ notes }) => notes.close()),
    leave: () => act(({ notes }) => notes.leave()),
    undo: () => act(({ notes }) => notes.undo()),
    wait: (ms: number) => hook.after(() => t.mock.timers.tick(ms)),
    /** "Library", another voice model, "Back" of the browser. */
    closeBook: () => hook.unmount(),
  };
};

test('the first press saves, the second opens the card and deletes nothing, the third closes it', async (t) => {
  const book = await openBook(t);
  await book.press(3);
  assert.deepEqual([book.items, book.card, book.message?.kind], [[3], null, 'bookmarked']);
  await book.press(3);
  assert.deepEqual([book.card?.isWriting, book.card?.place, book.message], [true, 'text', null]);
  await book.press(3);
  assert.deepEqual([book.card, book.items, server.calls], [null, [3], ['PUT 3 null']]);
});

/** What the page doesn't know when the sign is pressed. */
const UNKNOWN: [string, (t: TestContext) => Promise<Awaited<ReturnType<typeof openBook>>>][] = [
  ['the list could not be loaded', async (t) => {
    server.listRefusal = refused('StorageFailed', 4001, 'Lectrice could not write to the disk.', 500);
    const book = await openBook(t);
    assert.equal(book.now.bookmarks.problem, 'Your bookmarks could not be loaded.');
    server.listRefusal = null;
    return book;
  }],
  ['the list could not be loaded, and still can not', async (t) => {
    server.listRefusal = refused('StorageFailed', 4001, 'Lectrice could not write to the disk.', 500);
    return openBook(t);
  }],
  ['the note was written in another tab', async (t) => {
    server.kept.clear();
    const book = await openBook(t);
    keep([3, 'Tides']);
    return book;
  }],
];
for (const [name, open] of UNKNOWN) {
  test(`a press never touches a note that the page doesn't know of: ${name}`, async (t) => {
    keep([3, 'Tides']);
    const book = await open(t);
    await book.press(3);
    assert.equal(server.kept.get(3)?.note, 'Tides');
    assert.equal(book.message, null, 'nothing was done that "Undo" could take back');
    if (server.listRefusal) return;
    assert.deepEqual([book.items, book.card?.sentenceId, book.card?.isWriting], [['3 Tides'], 3, false], 'the note is shown instead');
  });
}

test('"Add a note" before the answer has come shows the note that is there', async (t) => {
  const book = await openBook(t);
  keep([3, 'Tides']);
  let arrive = () => {};
  server.waits = new Promise((resolve) => { arrive = resolve; });
  await book.press(3);
  await book.act(({ notes }) => notes.addNote());
  assert.equal(book.card?.startText, '');
  await book.act(arrive);
  assert.deepEqual([book.card?.startText, book.card?.isWriting, server.kept.get(3)?.note], ['Tides', false, 'Tides']);
});

test('a note that comes with the answer is shown, also when another sentence was pressed meanwhile', async (t) => {
  const book = await openBook(t);
  keep([3, 'Tides']);
  let arrive = () => {};
  server.waits = new Promise((resolve) => { arrive = resolve; });
  await book.press(3);
  await book.press(9);
  server.waits = null;
  await book.act(arrive);
  assert.deepEqual([book.items, book.card, book.message?.kind], [['3 Tides', 9], null, 'bookmarked']);
});

test('a press and its "Undo" before the list is there leave a note alone', async (t) => {
  keep([3, 'Tides'], [5]);
  let arrive = () => {};
  const { fetch } = globalThis;
  globalThis.fetch = async (input, init) => {
    if ((init?.method ?? 'GET') === 'GET') await new Promise<void>((resolve) => { arrive = resolve; });
    return fetch(input, init);
  };
  const book = await openBook(t);
  await book.press(3);
  await book.undo();
  globalThis.fetch = fetch;
  await book.act(arrive);
  assert.deepEqual([server.kept.get(3)?.note, book.items, server.calls.filter((call) => call.startsWith('DELETE'))], ['Tides', ['3 Tides', 5], []]);
});

test('pressed while its note is still being saved, a sentence keeps the note', async (t) => {
  keep([3]);
  const book = await openBook(t);
  await book.press(3);
  await book.write('Tides');
  let arrive = () => {};
  server.waits = new Promise((resolve) => { arrive = resolve; });
  await book.closeBook();
  t.mock.timers.reset();
  const again = await openBook(t);
  await again.press(3);
  await again.act(arrive);
  assert.deepEqual([server.kept.get(3)?.note, again.items, again.card?.startText], ['Tides', ['3 Tides'], 'Tides']);
});

test('"Undo" right after saving takes the bookmark away again', async (t) => {
  const book = await openBook(t);
  await book.press(3);
  await book.undo();
  assert.deepEqual([book.items, book.message, server.calls], [[], null, ['PUT 3 null', 'DELETE 3']]);
});

test('"Add a note" belongs to the sentence that was saved', async (t) => {
  const book = await openBook(t);
  await book.press(3);
  await book.act(({ notes }) => notes.addNote());
  assert.deepEqual([book.card?.sentenceId, book.card?.isWriting], [3, true]);
});

test('a note opens for reading; "Edit" writes on, and closing saves it with a way back', async (t) => {
  keep([3, 'Tides']);
  const book = await openBook(t);
  await book.press(3);
  assert.equal(book.card?.isWriting, false);
  await book.close();
  assert.deepEqual([book.message, server.calls], [null, []], 'only looked at');
  await book.press(3);
  await book.act(({ notes }) => notes.edit());
  assert.deepEqual([book.card?.isWriting, book.card?.startText], [true, 'Tides']);
  await book.write('Tides\nand boats');
  await book.close();
  assert.deepEqual([book.card, book.message?.kind, book.items], [null, 'noteSaved', ['3 Tides\nand boats']]);
  await book.undo();
  assert.deepEqual([book.items, server.calls.at(-1)], [['3 Tides'], 'PUT 3 "Tides"']);
});

test('what is typed is saved two seconds after the last letter, and Undo still brings back what was there before the card', async (t) => {
  keep([3]);
  const book = await openBook(t);
  await book.press(3);
  await book.write('Ti');
  await book.wait(1900);
  await book.write('Tid');
  await book.wait(1900);
  assert.deepEqual(server.calls, []);
  await book.wait(100);
  assert.deepEqual([server.calls, book.card?.isWriting], [['PUT 3 "Tid"'], true]);
  await book.close();
  assert.deepEqual([server.calls.length, book.message?.kind], [1, 'noteSaved']);
  await book.undo();
  assert.deepEqual([book.items, server.calls.at(-1)], [[3], 'PUT 3 ""']);
});

test('an emptied note leaves the bookmark without one', async (t) => {
  keep([3, 'Tides']);
  const book = await openBook(t);
  await book.press(3);
  await book.act(({ notes }) => notes.edit());
  await book.write('  \n ');
  await book.close();
  assert.deepEqual([book.items, server.calls], [[3], ['PUT 3 ""']]);
});

for (const way of ['a jump', 'the library', 'another card', 'saving another sentence'] as const) {
  test(`the note is saved when the card goes by ${way}`, async (t) => {
    keep([3], [9, 'Boats']);
    const book = await openBook(t);
    await book.press(3);
    await book.write('Tides');
    if (way === 'a jump') await book.leave();
    if (way === 'the library') await book.closeBook();
    if (way === 'another card') await book.press(9);
    if (way === 'saving another sentence') await book.press(5);
    assert.equal(server.calls[0], 'PUT 3 "Tides"');
    if (way === 'another card') assert.deepEqual([book.card?.sentenceId, book.card?.isWriting], [9, false]);
  });
}

test('on a full disk the card stays open with the text and says why; the next try saves it', async (t) => {
  keep([3]);
  const book = await openBook(t);
  await book.press(3);
  await book.write('Tides');
  server.refusal = FULL;
  await book.close();
  assert.deepEqual([book.card?.problem, book.card?.isClosing, book.now.bookmarks.problem], ["The note was not saved. There isn't enough free space. Free some space, then try again.", false, null]);
  server.refusal = null;
  await book.close();
  assert.deepEqual([book.card, book.items], [null, ['3 Tides']]);
});

test('a note that is refused after its card is gone is kept, and opens again with its text', async (t) => {
  keep([3, 'Old']);
  const book = await openBook(t);
  await book.press(3);
  await book.act(({ notes }) => notes.edit());
  await book.write('Tides');
  server.refusal = FULL;
  await book.leave();
  const [left] = book.now.left;
  assert.deepEqual([left.note, left.problem.startsWith('The note was not saved.'), book.items], ['Tides', true, ['3 Old']]);
  await book.act(({ notes }) => notes.openLeftNote(left));
  assert.deepEqual([book.now.left, book.card?.startText, book.card?.isWriting], [[], 'Tides', true]);
  server.refusal = null;
  await book.close();
  assert.deepEqual([book.items, book.message?.kind], [['3 Tides'], 'noteSaved']);
});

test('in the library a note that was refused can be saved again; one of a book that is gone is let go', async (t) => {
  keep([3]);
  const book = await openBook(t);
  await book.press(3);
  await book.write('Tides');
  server.refusal = FULL;
  await book.leave();
  await book.act(({ left }) => retryLeftNote(left[0]));
  assert.equal(book.now.left.length, 1);
  server.refusal = null;
  await book.act(({ left }) => retryLeftNote(left[0]));
  assert.deepEqual([book.now.left, server.kept.get(3)?.note], [[], 'Tides']);
});

test('a removed bookmark comes back with its note, also with letters that were not saved yet', async (t) => {
  keep([3, 'Tides']);
  const book = await openBook(t);
  await book.press(3);
  await book.act(({ notes }) => notes.edit());
  await book.write('Tides and boats');
  await book.act(({ notes }) => notes.removeBookmark());
  assert.deepEqual([book.items, book.card, book.message?.kind, book.now.bookmarks.deleted], [[], null, 'deleted', null]);
  await book.undo();
  assert.deepEqual([book.items, server.calls], [['3 Tides and boats'], ['DELETE 3', 'PUT 3 "Tides and boats"']]);
  await book.act(({ notes }) => notes.press(3));
  await book.act(({ notes }) => notes.removeBookmark());
  await book.press(3);
  assert.deepEqual(book.items, ['3 Tides and boats'], 'saved again soon');
});

test('deleted in the list, a bookmark can be brought back there with its note, for eight seconds', async (t) => {
  keep([3, 'Tides']);
  const book = await openBook(t);
  const removeInList = () => book.act(({ bookmarks }) => bookmarks.removeInList(bookmarks.items[0]));
  await removeInList();
  assert.deepEqual([book.items, book.now.bookmarks.deleted?.note, book.message], [[], 'Tides', null]);
  await book.act(({ bookmarks }) => bookmarks.undoInList());
  assert.deepEqual(book.items, ['3 Tides']);
  await removeInList();
  await book.press(3);
  assert.deepEqual([book.items, book.now.bookmarks.deleted, book.message], [['3 Tides'], null, null], 'no "Undo" that would delete it for good');
  await removeInList();
  await book.wait(8000);
  assert.equal(book.now.bookmarks.deleted, null);
  await book.press(3);
  assert.deepEqual(book.items, [3]);
});

for (const where of ['the message', 'the list'] as const) {
  test(`"Undo" of a deleted bookmark in ${where} that is refused keeps the note for later`, async (t) => {
    keep([3, 'Tides']);
    const book = await openBook(t);
    if (where === 'the message') {
      await book.press(3);
      await book.act(({ notes }) => notes.removeBookmark());
    } else await book.act(({ bookmarks }) => bookmarks.removeInList(bookmarks.items[0]));
    server.refusal = FULL;
    if (where === 'the message') await book.undo();
    else await book.act(({ bookmarks }) => bookmarks.undoInList());
    assert.deepEqual([book.items, book.now.left.map((left) => left.note)], [[], ['Tides']]);
    server.refusal = null;
    await book.act(({ left }) => retryLeftNote(left[0]));
    assert.deepEqual([server.kept.get(3)?.note, book.now.left], ['Tides', []]);
  });
}

test('"Remove bookmark" on the card of a note that was refused can be undone, too', async (t) => {
  const book = await openBook(t);
  await book.act(() => keepLeftNote({ documentId: 'lamp-book', sentenceId: 3, before: '', note: 'Tides', problem: 'Full.' }));
  await book.act(({ notes, left }) => notes.openLeftNote(left[0]));
  await book.act(({ notes }) => notes.removeBookmark());
  assert.deepEqual([book.items, book.message?.kind], [[], 'deleted']);
  await book.undo();
  assert.deepEqual(book.items, ['3 Tides']);
});

test('a refused bookmark is told and taken back, with its message', async (t) => {
  keep([9]);
  const book = await openBook(t);
  server.refusal = refused('TooManyBookmarks', 1105, 'This book has 500 bookmarks, the most Lectrice keeps.', 409);
  await book.press(3);
  assert.deepEqual([book.items, book.message, book.now.bookmarks.problem], [[9], null, 'The bookmark was not saved. This book has 500 bookmarks, the most Lectrice keeps. Delete one to add another.']);
  server.refusal = FULL;
  await book.act(({ bookmarks }) => bookmarks.remove(9));
  assert.match(book.now.bookmarks.problem ?? '', /^The bookmark was not deleted\./);
  assert.deepEqual(book.items, [9]);
});

test('a slow save never comes after a newer one, and does not show over it', async (t) => {
  keep([3]);
  const book = await openBook(t);
  let arrive = () => {};
  server.waits = new Promise((resolve) => { arrive = resolve; });
  await book.press(3);
  await book.write('Ti');
  await book.wait(2000);
  await book.write('Tides');
  await book.close();
  assert.deepEqual([server.calls, book.card?.isClosing], [['PUT 3 "Ti"'], true]);
  server.waits = null;
  await book.act(arrive);
  assert.deepEqual([server.calls, book.items, book.card], [['PUT 3 "Ti"', 'PUT 3 "Tides"'], ['3 Tides'], null]);
});

test('typed back to what it was while a save is under way, the note is as it was', async (t) => {
  keep([3, 'Tides']);
  const book = await openBook(t);
  let arrive = () => {};
  server.waits = new Promise((resolve) => { arrive = resolve; });
  await book.press(3);
  await book.act(({ notes }) => notes.edit());
  await book.write('T');
  await book.wait(2000);
  await book.write('Tides');
  await book.close();
  server.waits = null;
  await book.act(arrive);
  assert.deepEqual([server.calls, server.kept.get(3)?.note, book.card, book.message], [['PUT 3 "T"', 'PUT 3 "Tides"'], 'Tides', null, null]);
});

test('closed while what is typed is on its way, the card waits for the answer', async (t) => {
  keep([3]);
  const book = await openBook(t);
  let arrive = () => {};
  server.waits = new Promise((resolve) => { arrive = resolve; });
  await book.press(3);
  await book.write('Tides');
  await book.wait(2000);
  await book.close();
  assert.equal(book.card?.isClosing, true);
  server.refusal = FULL;
  await book.act(arrive);
  assert.deepEqual([server.calls, book.card?.problem?.startsWith('The note was not saved.'), book.card?.isClosing], [['PUT 3 "Tides"'], true, false]);
  await book.write('');
  await book.leave();
  assert.deepEqual([book.now.left, server.calls.length], [[], 1], 'typed back to nothing, there is nothing left to save');
  server.refusal = null;
  await book.press(3);
  await book.write('Tides');
  await book.close();
  assert.deepEqual([server.kept.get(3)?.note, book.card, book.message?.kind], ['Tides', null, 'noteSaved']);
});

test('a book that is opened again right away waits for the last note', async (t) => {
  keep([3]);
  const book = await openBook(t);
  let arrive = () => {};
  await book.press(3);
  await book.write('Tides');
  server.waits = new Promise((resolve) => { arrive = resolve; });
  await book.closeBook();
  t.mock.timers.reset();
  const again = await openBook(t);
  assert.deepEqual(again.items, []);
  await again.act(arrive);
  assert.deepEqual(again.items, ['3 Tides']);
});

test('before the window closes the note is saved; if that fails it stays open once, not for ever', async (t) => {
  keep([3]);
  const book = await openBook(t);
  assert.equal(await finishWriting(), true);
  await book.press(3);
  await book.write('Tides');
  server.refusal = FULL;
  const answers: boolean[] = [];
  const closeWindow = () => book.act(() => void finishWriting().then((mayClose) => answers.push(mayClose)));
  await closeWindow();
  assert.deepEqual([answers, book.card?.problem !== null], [[false], true]);
  await closeWindow();
  assert.deepEqual(answers, [false, true]);
  await book.write('Tides!');
  server.refusal = null;
  await closeWindow();
  assert.deepEqual([answers, server.kept.get(3)?.note], [[false, true, true], 'Tides!']);
});

test('notes that wait to be saved keep the window open once, and closing tries them again', async (t) => {
  keep([3], [5]);
  const book = await openBook(t);
  server.refusal = FULL;
  for (const sentenceId of [3, 5]) {
    await book.press(sentenceId);
    await book.write(`Tides ${sentenceId}`);
    await book.leave();
  }
  await book.closeBook();
  const answers: boolean[] = [];
  const closeWindow = () => finishWriting().then((mayClose) => answers.push(mayClose));
  await closeWindow();
  assert.deepEqual([answers, server.calls.slice(-2)], [[false], ['PUT 3 "Tides 3"', 'PUT 5 "Tides 5"']], 'told by the library');
  await closeWindow();
  assert.deepEqual(answers, [false, true], 'not for ever');
  server.refusal = null;
  await closeWindow();
  assert.deepEqual([answers, [...server.kept.values()].map((bookmark) => bookmark.note)], [[false, true, true], ['Tides 3', 'Tides 5']]);
});

test('an old draft of a tab that comes back does not write over a newer note', async (t) => {
  keep([3, 'Newer'], [5, 'Same'], [7]);
  const draft = (sentenceId: number, before: string, note: string) => ({ documentId: 'lamp-book', sentenceId, before, note });
  sessionValues.setItem('lectrice.unsavedNotes', JSON.stringify([draft(3, 'Tides', 'Tides and boats'), draft(5, 'Old', 'Same'), draft(7, '', 'Gulls'), draft(9, 'Reef', 'Reefs')]));
  const book = await openBook(t);
  await book.act(() => startLeftNotes());
  assert.deepEqual([server.calls, book.now.left.map(({ sentenceId, note }) => [sentenceId, note])], [['PUT 7 "Gulls"'], [[3, 'Tides and boats'], [9, 'Reefs']]]);
  assert.equal(server.kept.get(3)?.note, 'Newer');
  assert.match(book.now.left[0].problem, /changed somewhere else/);
});

test('a reload in the middle of writing loses nothing', async (t) => {
  keep([3]);
  startLeftNotes();
  const book = await openBook(t);
  await book.press(3);
  await book.write('Tides');
  // The page goes, and the browser drops the request.
  server.refusal = FULL;
  await book.act(() => window.dispatchEvent(new Event('pagehide')));
  assert.match(sessionValues.getItem('lectrice.unsavedNotes') ?? '', /Tides/);
  server.refusal = null;
  server.calls = [];
  await book.act(() => startLeftNotes());
  assert.deepEqual(server.calls, ['PUT 3 "Tides"']);
  // Only here the card of before is still open, with what was typed.
  await book.close();
  assert.equal(sessionValues.getItem('lectrice.unsavedNotes'), null);
});

test('what was typed is there again after the page died without a word, also in the middle of a line', async (t) => {
  keep([3]);
  const book = await openBook(t);
  const inSession = () => sessionValues.getItem('lectrice.unsavedNotes');
  await book.press(3);
  await book.write('Tides');
  assert.match(inSession() ?? '', /Tides/, 'no letter waits for the two seconds');
  // Its process is gone: no `pagehide`, no timer, no request.
  const kept = inSession();
  await book.wait(2000);
  assert.deepEqual([server.calls, inSession()], [['PUT 3 "Tides"'], null], 'saved, it is nobody else\'s business any more');
  Object.assign(server, { calls: [], kept: new Map([[3, { sentenceId: 3, createdAt: CREATED }]]) });
  sessionValues.setItem('lectrice.unsavedNotes', kept ?? '');
  await book.act(() => startLeftNotes());
  assert.deepEqual([server.calls, inSession()], [['PUT 3 "Tides"'], null]);
});

const inWindow = (): string[] => (JSON.parse(sessionValues.getItem('lectrice.unsavedNotes') ?? '[]') as { sentenceId: number; note: string }[]).map(({ sentenceId, note }) => `${sentenceId} ${note}`);
/** The server's answers wait until the returned function is called. */
const holdAnswers = () => {
  let answer = () => {};
  server.waits = new Promise((resolve) => { answer = resolve; });
  return () => {
    server.waits = null;
    answer();
  };
};
const typed = (note: string, before = '') => ({ documentId: 'lamp-book', sentenceId: 3, before, note });

/** Ways to send a note whose card is gone. */
const SENDS: Record<string, (book: Awaited<ReturnType<typeof openBook>>) => Promise<void>> = {
  'its card was left': async (book) => {
    await book.press(3);
    await book.write('Tides');
    await book.leave();
  },
  'its book was left': async (book) => {
    await book.press(3);
    await book.write('Tides');
    await book.closeBook();
  },
  'it was refused before, and is tried again': async (book) => {
    await book.act(() => keepLeftNote({ ...typed('Tides'), problem: 'Full.' }));
    await book.act(({ left }) => retryLeftNote(left[0]));
  },
  'the page was loaded again': async (book) => {
    sessionValues.setItem('lectrice.unsavedNotes', JSON.stringify([typed('Tides')]));
    await book.act(() => startLeftNotes());
  },
  'its bookmark is brought back': async (book) => {
    await book.act(({ bookmarks }) => { void bookmarks.bringBack({ sentenceId: 3, createdAt: CREATED, note: 'Tides' }); });
  },
};
for (const [when, sends] of Object.entries(SENDS)) {
  test(`a note is kept for a reload until the server has answered, when ${when}`, async (t) => {
    keep([3]);
    const book = await openBook(t);
    const answer = holdAnswers();
    await sends(book);
    assert.deepEqual([server.calls, inWindow()], [['PUT 3 "Tides"'], ['3 Tides']]);
    assert.deepEqual(book.now.left, [], 'told to nobody as refused');
    await book.act(answer);
    assert.deepEqual([server.calls, inWindow(), server.kept.get(3)?.note], [['PUT 3 "Tides"'], [], 'Tides'], 'sent once');
  });
}

test('an undone note is kept the same way: the one that comes back', async (t) => {
  keep([3, 'Ebb']);
  const book = await openBook(t);
  await book.press(3);
  await book.act(({ notes }) => notes.edit());
  await book.write('Tides');
  await book.close();
  const answer = holdAnswers();
  await book.undo();
  assert.deepEqual(inWindow(), ['3 Ebb']);
  await book.act(answer);
  assert.deepEqual([inWindow(), server.kept.get(3)?.note], [[], 'Ebb']);
});

test('a note that is refused on its way is kept once, and stays', async (t) => {
  keep([3]);
  const book = await openBook(t);
  const answer = holdAnswers();
  await SENDS['its card was left'](book);
  server.refusal = FULL;
  await book.act(answer);
  assert.deepEqual([book.now.left.map(({ note }) => note), inWindow()], [['Tides'], ['3 Tides']]);
});

test('the page ends a second time while the note of the first time is on its way: it is saved once, by whoever comes first', async (t) => {
  for (const [hasArrived, calls] of [[false, ['PUT 3 "Tides"', 'PUT 3 "Tides"']], [true, ['PUT 3 "Tides"']]] as const) {
    Object.assign(server, { calls: [], kept: new Map() });
    keep([3]);
    const book = await openBook(t);
    const answerTheOldPage = holdAnswers();
    await SENDS['the page was loaded again'](book);
    // Its process is gone, and nobody hears the answer any more.
    const kept = sessionValues.getItem('lectrice.unsavedNotes');
    server.waits = null;
    if (hasArrived) keep([3, 'Tides']);
    sessionValues.setItem('lectrice.unsavedNotes', kept ?? '');
    await book.act(() => startLeftNotes());
    assert.deepEqual([server.calls, server.kept.get(3)?.note], [calls, 'Tides']);
    await book.act(answerTheOldPage);
    await book.closeBook();
    t.mock.timers.reset();
  }
});

test('two notes of one sentence come back in the order they were typed', async (t) => {
  keep([3]);
  sessionValues.setItem('lectrice.unsavedNotes', JSON.stringify([typed('Tides'), typed('Tides and boats', 'Tides')]));
  const book = await openBook(t);
  await book.act(() => startLeftNotes());
  assert.deepEqual([server.calls, server.kept.get(3)?.note, book.now.left, inWindow()], [['PUT 3 "Tides"', 'PUT 3 "Tides and boats"'], 'Tides and boats', [], []]);
});

test('the window waits for a note on its way', async (t) => {
  const { useHasUnsavedNotes } = await app.load<typeof import('../src/hooks/leftNotes.ts')>('/src/hooks/leftNotes.ts');
  const shell = await renderHook(useHasUnsavedNotes, undefined);
  t.after(() => shell.unmount());
  keep([3]);
  const book = await openBook(t);
  const answer = holdAnswers();
  await SENDS['its book was left'](book);
  assert.equal(shell.now, true);
  const answers: boolean[] = [];
  void finishWriting().then((mayClose) => answers.push(mayClose));
  await shell.after(() => {});
  assert.deepEqual(answers, []);
  await shell.after(answer);
  assert.deepEqual([answers, shell.now, server.kept.get(3)?.note], [[true], false, 'Tides']);
});

test('a note that was refused outlives the page, too', async (t) => {
  keep([3]);
  const book = await openBook(t);
  await book.press(3);
  await book.write('Tides');
  server.refusal = FULL;
  await book.leave();
  assert.match(sessionValues.getItem('lectrice.unsavedNotes') ?? '', /Tides/);
  await book.act(({ left }) => left.forEach(takeLeftNote));
  assert.equal(sessionValues.getItem('lectrice.unsavedNotes'), null);
});

test('the shell is told while a card is open, and hears whether the window may close', async (t) => {
  const { useWindowClosing } = await app.load<typeof import('../src/desktop/hooks/useWindowClosing.ts')>('/src/desktop/hooks/useWindowClosing.ts');
  const told: string[] = [];
  let ask = () => {};
  const commands = {
    noteOpen: async (open: boolean) => { told.push(`open ${open}`); },
    onWindowClosing: (listener: () => void) => {
      ask = listener;
      return () => {};
    },
    windowCloseAnswer: async (mayClose: boolean) => { told.push(`close ${mayClose}`); },
  } as unknown as DesktopCommands;
  const shell = await renderHook(useWindowClosing, commands);
  t.after(() => shell.unmount());
  keep([3]);
  const book = await openBook(t);
  await book.press(3);
  await book.write('Tides');
  await book.act(() => ask());
  await book.act(() => t.mock.timers.tick(200));
  assert.deepEqual([told, server.kept.get(3)?.note], [['open false', 'open true', 'close true', 'open false'], 'Tides']);
  await book.act(() => keepLeftNote({ documentId: 'lamp-book', sentenceId: 3, before: 'Tides', note: 'Ebb', problem: 'Full.' }));
  assert.equal(told.at(-1), 'open true', 'and while a note waits to be saved');
});
