import { storage } from './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, serve } from './harness/server.ts';
import type { BackupSummary, DesktopCommands, RestoreReport, SavedBackup } from '../src/desktop/commands/types.ts';
import { backupProblem, forgetWaitingText, madeText, reportLines, reportTitle, savedText, summaryLines, waitingLine } from '../src/desktop/utils/backupText.ts';
import type { BackupAction } from '../src/desktop/utils/backupText.ts';
import { DesktopError as PlainDesktopError } from '../src/desktop/commands/errors.ts';
import type { BackupSettings } from '../src/utils/backupSettings.ts';

const app = await openApp();
after(() => app.close());
const settings = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');
const { applyBackup, toBackup } = await app.load<typeof import('../src/utils/backupSettings.ts')>('/src/utils/backupSettings.ts');
const { useBackup } = await app.load<typeof import('../src/desktop/hooks/useBackup.ts')>('/src/desktop/hooks/useBackup.ts');
const { DesktopError } = await app.load<typeof import('../src/desktop/commands/errors.ts')>('/src/desktop/commands/errors.ts');
const { useBookmarks } = await app.load<typeof import('../src/hooks/useBookmarks.ts')>('/src/hooks/useBookmarks.ts');

const { voiceSetting, speedSetting, readAloudSetting, textSizeSetting, paperSetting, lettersSetting, linesSetting, spacingSetting, widthSetting, quietSetting, stepBackSetting, stayAwakeSetting, letterKeysSetting, pausesSetting, backupSavedAtSetting } = settings;
const KEPT = { voice: voiceSetting, speed: speedSetting, readAloud: readAloudSetting, textSize: textSizeSetting, paper: paperSetting, letters: lettersSetting, lines: linesSetting, spacing: spacingSetting, width: widthSetting, quiet: quietSetting, stepBack: stepBackSetting, stayAwake: stayAwakeSetting, letterKeys: letterKeysSetting, pauses: pausesSetting };
const USUAL_PAGE = { paper: 'system', letters: 'usual', lines: 'usual', spacing: 'usual', width: 'usual', quiet: false } as const;
const PAGE_THERE = { paper: 'strongDark', letters: 'clear', lines: 'wide', spacing: 'wider', width: 'narrow', quiet: true } as const;
const HERE: BackupSettings = { speedPercent: 100, readSkipped: false, readFootnotes: false, textSize: 19, theme: 'system', page: USUAL_PAGE, stepBack: true, stayAwake: true, letterKeys: true, pauses: 'natural' };
const THERE: BackupSettings = { voiceId: 'am_adam', speedPercent: 137, readSkipped: true, readFootnotes: true, textSize: 27, theme: 'dark', page: PAGE_THERE, stepBack: false, stayAwake: false, letterKeys: false, pauses: 'long' };
const THERE_IN_USE: BackupSettings = { voiceId: 'am_adam', speedPercent: 135, readSkipped: true, readFootnotes: true, textSize: 26, theme: 'dark', page: PAGE_THERE, stepBack: false, stayAwake: false, letterKeys: false, pauses: 'long' };

const SUMMARY: BackupSummary = { createdAt: '2026-12-23T12:00:00Z', device: 'android', booksHere: 5, booksMissing: 7, booksWithNothing: 0, booksSkipped: 0, hasSettings: true };
const NOTHING: RestoreReport = { booksUpdated: 0, booksUnchanged: 0, booksWaiting: 0, booksLeftOut: 0, booksWithNothing: 0, booksSkipped: 0, booksFailed: 0, bookmarksLeftOut: 0, notesLeftOut: 0, notesReplaced: 0, notesNotUsed: 0, openBookKeptPlace: false, settings: null };

beforeEach(() => {
  voiceSetting.set(null);
  speedSetting.set(100);
  readAloudSetting.set({ skippedBlocks: false, footnotes: false });
  textSizeSetting.set(19);
  paperSetting.set('system');
  lettersSetting.set('usual');
  linesSetting.set('usual');
  spacingSetting.set('usual');
  widthSetting.set('usual');
  quietSetting.set('off');
  stepBackSetting.set('on');
  stayAwakeSetting.set('on');
  letterKeysSetting.set('on');
  pausesSetting.set('natural');
  backupSavedAtSetting.set(null);
  storage.clear();
});

test('a backup takes the settings in use, and no voice while none was picked', () => {
  assert.deepEqual(toBackup(KEPT), HERE);
  voiceSetting.set('bf_emma');
  assert.deepEqual(toBackup(KEPT), { voiceId: 'bf_emma', ...HERE });
});

test("restored settings come to the page's own steps, are in use at once and there at the next start", () => {
  applyBackup(THERE, KEPT);
  assert.deepEqual(toBackup(KEPT), THERE_IN_USE);
  assert.deepEqual(['voice', 'speed', 'textSize', 'theme', 'paper', 'letters', 'lines', 'spacing', 'width', 'quiet', 'stepBack', 'stayAwake', 'letterKeys', 'pauses', 'readAloud'].map((key) => storage.getItem(`lectrice.${key}`)), ['am_adam', '135', '26', 'dark', 'strongDark', 'clear', 'wide', 'wider', 'narrow', 'on', 'off', 'off', 'off', 'long', '{"skippedBlocks":true,"footnotes":true}']);
  applyBackup({ speedPercent: 9000, textSize: 1 }, KEPT);
  assert.deepEqual([speedSetting.get(), textSizeSetting.get()], [200, 15]);
});

test('a setting that is missing or makes no sense leaves the one here alone', () => {
  applyBackup(THERE_IN_USE, KEPT);
  applyBackup({}, KEPT);
  assert.deepEqual(toBackup(KEPT), THERE_IN_USE);
  const nonsense = { voiceId: '', speedPercent: Number.NaN, readSkipped: 'no', readFootnotes: null, textSize: '12', theme: 'pink', page: { paper: 'pink', letters: 7, lines: null, spacing: '', width: 'WIDE', quiet: 'yes', screenOn: true }, stepBack: 0, stayAwake: 'yes', letterKeys: null, pauses: 'Long' } as unknown as BackupSettings;
  applyBackup(nonsense, KEPT);
  assert.deepEqual(toBackup(KEPT), THERE_IN_USE);
  applyBackup({ page: null } as unknown as BackupSettings, KEPT);
  assert.deepEqual(toBackup(KEPT), THERE_IN_USE);
  applyBackup({ readFootnotes: false }, KEPT);
  assert.deepEqual(readAloudSetting.get(), { skippedBlocks: true, footnotes: false }, 'one switch leaves the other');
});

type Call = [command: string, args?: unknown];
type Shell = Partial<Pick<DesktopCommands, 'backupSave' | 'backupOpen' | 'backupRestore' | 'backupDiscard' | 'backupForgetWaiting'>>;

/** The page with a shell that answers as told; everything that is asked and told ends up in `calls`. */
const openPage = async (t: TestContext, shell: Shell, openBooks: readonly string[] = []) => {
  const calls: Call[] = [];
  const noted = <Args extends unknown[], Answer>(name: string, answer: (...args: Args) => Promise<Answer>) => (...args: Args) => {
    calls.push(args.length === 0 ? [name] : [name, args[0]]);
    return answer(...args);
  };
  const commands = {
    backupSave: noted('save', shell.backupSave ?? (async () => null)),
    backupOpen: noted('open', shell.backupOpen ?? (async () => ({ token: 't1', summary: SUMMARY }))),
    backupRestore: noted('restore', shell.backupRestore ?? (async () => NOTHING)),
    backupDiscard: noted('discard', shell.backupDiscard ?? (async () => {})),
    backupForgetWaiting: noted('forget', shell.backupForgetWaiting ?? (async () => 3)),
  } as unknown as DesktopCommands;
  const report = (_: string, title: string) => () => { calls.push(['toast', title]); };
  const hook = await renderHook(() => useBackup({ commands, openBooks: () => openBooks, report, onBooksChanged: () => { calls.push(['books changed']); } }), undefined);
  t.after(() => hook.unmount());
  let leave = () => {};
  await hook.after(() => { leave = hook.now.show(); });
  return { hook, calls, leave: () => hook.after(() => leave()) };
};

const refusing = (name: ConstructorParameters<typeof DesktopError>[0]) => () => Promise.reject(new DesktopError(name, 1, 'raw message'));
const quiet = (t: TestContext) => t.mock.method(console, 'error', () => {});
/** An answer that comes when the test says so. */
const later = <Value>() => {
  let settle: { resolve: (value: Value) => void; reject: (cause: unknown) => void };
  const promise = new Promise<Value>((resolve, reject) => { settle = { resolve, reject }; });
  return { ask: () => promise, resolve: (value: Value) => settle.resolve(value), reject: (cause: unknown) => settle.reject(cause) };
};

const SAVED: SavedBackup = { savedAt: '2026-12-23T12:00:00Z', books: 3, booksLeftOut: 0, waitingLeftOut: 0 };

test('saving hands over the settings and says when and how much; a closed dialog and a failure change nothing', async (t) => {
  quiet(t);
  const answers: DesktopCommands['backupSave'][] = [async () => null, refusing('StorageFull'), async () => SAVED];
  const { hook, calls } = await openPage(t, { backupSave: (kept) => answers.shift()!(kept) });
  await hook.after(() => hook.now.save());
  assert.deepEqual([hook.now.step, hook.now.savedAt, hook.now.problem], [{ kind: 'idle' }, null, null]);
  await hook.after(() => hook.now.save());
  assert.deepEqual([hook.now.step, hook.now.savedAt], [{ kind: 'idle' }, null]);
  assert.match(hook.now.problem ?? '', /not saved.*Free some space/);
  await hook.after(() => hook.now.save());
  assert.deepEqual([hook.now.step, hook.now.savedAt, hook.now.problem], [{ kind: 'saved', backup: SAVED }, '2026-12-23T12:00:00Z', null]);
  assert.deepEqual(calls[0], ['save', HERE]);
});

test('only one thing at a time: a second press while a dialog is open does nothing', async (t) => {
  const { hook, calls } = await openPage(t, { backupOpen: later<null>().ask });
  await hook.after(() => hook.now.open());
  await hook.after(() => {
    hook.now.open();
    hook.now.save();
  });
  assert.deepEqual(calls, [['open']]);
});

test('the question comes before anything changes, and cancelling it lets go of the file', async (t) => {
  const { hook, calls } = await openPage(t, {});
  await hook.after(() => hook.now.open());
  assert.deepEqual(hook.now.step, { kind: 'asking', token: 't1', summary: SUMMARY });
  await hook.after(() => hook.now.close());
  assert.deepEqual(hook.now.step, { kind: 'idle' });
  assert.deepEqual(calls, [['open'], ['discard', 't1']]);
  assert.deepEqual(toBackup(KEPT), HERE);
});

test('leaving the page with the question open cancels it, once', async (t) => {
  const { hook, calls, leave } = await openPage(t, {});
  await hook.after(() => hook.now.open());
  await leave();
  assert.deepEqual(hook.now.step, { kind: 'idle' });
  assert.deepEqual(calls, [['open'], ['discard', 't1']]);
});

test('a file picked after the page was left is let go, and no question waits there later', async (t) => {
  const picked = later<{ token: string; summary: BackupSummary }>();
  const { hook, calls, leave } = await openPage(t, { backupOpen: picked.ask });
  await hook.after(() => hook.now.open());
  await leave();
  await hook.after(() => picked.resolve({ token: 't1', summary: SUMMARY }));
  await hook.after(() => { hook.now.show(); });
  assert.deepEqual(hook.now.step, { kind: 'idle' });
  assert.deepEqual(calls, [['open'], ['discard', 't1']]);
});

test('a restore names the heard and the shown book, puts the settings to use and has the books read again', async (t) => {
  const result = { ...NOTHING, booksUpdated: 4, openBookKeptPlace: true, settings: THERE };
  const { hook, calls } = await openPage(t, { backupRestore: async () => result }, ['bird-book', 'lamp-book']);
  await hook.after(() => hook.now.open());
  await hook.after(() => hook.now.restore(true));
  assert.deepEqual(hook.now.step, { kind: 'restored', report: result, openBooks: 2 });
  assert.deepEqual(toBackup(KEPT), THERE_IN_USE);
  await hook.after(() => hook.now.close());
  assert.deepEqual(hook.now.step, { kind: 'idle' });
  assert.deepEqual(calls, [['open'], ['restore', { token: 't1', withSettings: true, openBooks: ['bird-book', 'lamp-book'] }], ['books changed']], 'the shell has let go of the file itself');
});

test('without the settings, those here stay', async (t) => {
  const { hook, calls } = await openPage(t, {});
  await hook.after(() => hook.now.open());
  await hook.after(() => hook.now.restore(false));
  assert.deepEqual(calls[1], ['restore', { token: 't1', withSettings: false, openBooks: [] }]);
  assert.deepEqual(toBackup(KEPT), HERE);
});

test('a restore that has begun is not cancelled; after a failure it can be tried again', async (t) => {
  quiet(t);
  const first = later<RestoreReport>();
  const answers = [first.ask, async () => NOTHING];
  const { hook, calls } = await openPage(t, { backupRestore: () => answers.shift()!() });
  await hook.after(() => hook.now.open());
  await hook.after(() => hook.now.restore(true));
  await hook.after(() => hook.now.close());
  assert.equal(hook.now.step.kind, 'restoring');
  await hook.after(() => first.reject(new DesktopError('StorageFailed', 1, 'raw message')));
  assert.equal(hook.now.step.kind, 'asking');
  assert.match(hook.now.problem ?? '', /Press Restore again/);
  await hook.after(() => hook.now.restore(true));
  assert.deepEqual([hook.now.step.kind, hook.now.problem], ['restored', null]);
  assert.deepEqual(calls.map(([name]) => name), ['open', 'restore', 'books changed', 'restore', 'books changed'], 'some books can have changed before it failed');
});

test('when the shell no longer has the file, the question goes and the page says to choose it again', async (t) => {
  quiet(t);
  const { hook, calls } = await openPage(t, { backupRestore: refusing('FileUnreadable') });
  await hook.after(() => hook.now.open());
  await hook.after(() => hook.now.restore(true));
  assert.deepEqual(hook.now.step, { kind: 'idle' });
  assert.match(hook.now.problem ?? '', /Choose the file again/);
  assert.ok(!calls.some(([name]) => name === 'discard'));
});

test('what fails after the page was left is told in a toast; a report waits until it is seen', async (t) => {
  const saving = later<null>();
  const restoring = later<RestoreReport>();
  const { hook, calls, leave } = await openPage(t, { backupSave: saving.ask, backupRestore: restoring.ask });
  await hook.after(() => hook.now.save());
  await leave();
  await hook.after(() => saving.reject(new DesktopError('StorageFull', 1, 'raw message')));
  assert.deepEqual([hook.now.step, hook.now.problem], [{ kind: 'idle' }, null]);
  assert.deepEqual(calls.at(-1), ['toast', "Couldn't save the backup"]);

  let leaveAgain = () => {};
  await hook.after(() => { leaveAgain = hook.now.show(); });
  await hook.after(() => hook.now.open());
  await hook.after(() => hook.now.restore(true));
  await hook.after(() => leaveAgain());
  await hook.after(() => restoring.resolve(NOTHING));
  assert.deepEqual(hook.now.step, { kind: 'restored', report: NOTHING, openBooks: 0 });
});

test('forgetting the waiting books has them counted again; while it runs nothing else begins', async (t) => {
  const answer = later<number>();
  const { hook, calls } = await openPage(t, { backupForgetWaiting: answer.ask });
  await hook.after(() => hook.now.forgetWaiting());
  await hook.after(() => {
    hook.now.forgetWaiting();
    hook.now.open();
  });
  assert.deepEqual([hook.now.step, calls], [{ kind: 'busy' }, [['forget']]]);
  await hook.after(() => answer.resolve(3));
  assert.deepEqual([hook.now.step, hook.now.problem, calls], [{ kind: 'idle' }, null, [['forget'], ['books changed']]]);
});

test('waiting books that could not be forgotten say so, and are counted again', async (t) => {
  quiet(t);
  const { hook, calls } = await openPage(t, { backupForgetWaiting: refusing('StorageFailed') });
  await hook.after(() => hook.now.forgetWaiting());
  assert.deepEqual(hook.now.step, { kind: 'idle' });
  assert.match(hook.now.problem ?? '', /were not forgotten\. Press Forget again/);
  assert.deepEqual(calls, [['forget'], ['books changed']]);
});

test('the line and the question say how many books wait and what is lost', () => {
  assert.deepEqual([waitingLine(1), waitingLine(3), waitingLine(1200)], ['1 book waits for its PDF.', '3 books wait for their PDF.', '1,200 books wait for their PDF.']);
  assert.equal(forgetWaitingText(3).title, 'Forget these 3 books?');
  assert.match(forgetWaitingText(3).text, /saved places, bookmarks with their notes, and names of 3 books .* will be gone/);
  assert.match(forgetWaitingText(1).text, /saved place, the bookmarks with their notes and the name of 1 book .* will be gone/);
});

const bookServer = (book: { title: string; marks: number[] }) => {
  const asked: string[] = [];
  serve(({ url }) => {
    const path = url.pathname.replace('/api/documents/bird-book', '');
    asked.push(path);
    if (path === '/bookmarks') return json({ items: book.marks.map((sentenceId) => ({ sentenceId, createdAt: '2026-12-01T00:00:00Z' })) });
    return json({ id: 'bird-book', title: book.title, lastSentenceId: 7, isOutdated: false, blocks: [] });
  });
  return asked;
};

test('after a restore the bookmarks of the open book are read again', async (t) => {
  const book = { title: 'birds.pdf', marks: [3] };
  bookServer(book);
  const text: Block[] = [];
  const hook = await renderHook((version: number) => useBookmarks('bird-book', text, version), 0);
  t.after(() => hook.unmount());
  assert.deepEqual(hook.now.items.map(({ sentenceId }) => sentenceId), [3]);
  book.marks = [3, 9];
  await hook.rerender(1);
  assert.deepEqual(hook.now.items.map(({ sentenceId }) => sentenceId), [3, 9]);
});

test('the question says what is in the file', () => {
  assert.equal(madeText(SUMMARY), 'Made on 23 December 2026 on a phone.');
  assert.equal(madeText({ ...SUMMARY, device: 'other' }), 'Made on 23 December 2026.');
  assert.deepEqual(summaryLines(SUMMARY), ['5 books are here: place and bookmarks come back', '7 books are missing: place and bookmarks come back when you open their PDF']);
  assert.deepEqual(summaryLines({ ...SUMMARY, booksHere: 1, booksMissing: 1, booksSkipped: 1 }), ['1 book is here: place and bookmarks come back', '1 book is missing: place and bookmarks come back when you open its PDF', "1 book in the file can't be read and is left out"]);
  assert.deepEqual(summaryLines({ ...SUMMARY, booksHere: 0, booksMissing: 0 }), ['There are no books in it']);
  assert.deepEqual(summaryLines({ ...SUMMARY, booksHere: 0, booksMissing: 3, booksWithNothing: 33 }), ['3 books are missing: place and bookmarks come back when you open their PDF', '33 books have no place, bookmark or name to bring back']);
  assert.deepEqual(summaryLines({ ...SUMMARY, booksHere: 0, booksMissing: 0, booksWithNothing: 1 }), ['1 book has no place, bookmark or name to bring back']);
});

test('the report says what was restored, what waits and what was left out', () => {
  assert.deepEqual(reportLines(NOTHING, 1), []);
  assert.deepEqual(reportLines({ ...NOTHING, booksWaiting: 3, booksWithNothing: 33 }, 0), ['3 books wait for their PDF: open it, and they continue at the old place', '33 books had no place, bookmark or name to bring back']);
  assert.equal(reportTitle(NOTHING), 'Backup restored');
  const mixed: RestoreReport = { booksUpdated: 4, booksUnchanged: 1, booksWaiting: 7, booksLeftOut: 26, booksWithNothing: 5, booksSkipped: 2, booksFailed: 1, bookmarksLeftOut: 1, notesLeftOut: 0, notesReplaced: 1, notesNotUsed: 2, openBookKeptPlace: true, settings: {} };
  assert.equal(reportTitle(mixed), 'Not everything was restored');
  assert.deepEqual(reportLines(mixed, 1), [
    '1 book could not be changed and is as before. Restore the backup again to try once more',
    '4 books restored',
    '1 book had everything already',
    '7 books wait for their PDF: open it, and they continue at the old place',
    '5 books had no place, bookmark or name to bring back',
    'The open book kept its place',
    'The settings from the backup are in use',
    '1 note here was replaced by the one in the backup, which was changed later',
    '2 notes in the backup were not used: their bookmarks have others here',
    '1 bookmark was left out: there is no room for more',
    '26 books were left out: too many wait for their PDF already. Open some of those PDFs, then restore the backup again',
    "2 books in the file can't be read and are left out",
  ]);
  assert.deepEqual(reportLines({ ...NOTHING, openBookKeptPlace: true }, 2), ['The open books kept their places']);
  assert.deepEqual(reportLines({ ...NOTHING, notesReplaced: 1200, notesNotUsed: 1 }, 0), [
    '1,200 notes here were replaced by the ones in the backup, which were changed later',
    '1 note in the backup was not used: its bookmark has another one here',
  ]);
  const saved = (books: number, booksLeftOut = 0, waitingLeftOut = 0) => savedText({ ...SAVED, books, booksLeftOut, waitingLeftOut });
  assert.deepEqual([saved(0), saved(1), saved(1200)], ['Saved. There are no books in it yet.', 'Saved, with 1 book.', 'Saved, with 1,200 books.']);
  assert.equal(saved(9, 1, 2), "Saved, with 9 books. 1 book is not in the file: it can't be read, or there was no room for it. For 2 books without their PDF there was no room in the file.");
  assert.equal(saved(0, 2), "Saved. 2 books are not in the file: they can't be read, or there was no room for them.");
});

test('every failure says what happened and what to do, in words of its own', () => {
  const next = /[Aa]gain|Choose|Update|Free/;
  for (const action of ['save', 'open', 'restore', 'forgetWaiting'] satisfies BackupAction[]) {
    for (const name of ['StorageFull', 'StorageFailed', 'BackupInvalid', 'BackupTooNew', 'FileUnreadable', 'Internal'] as const) {
      const text = backupProblem(action, new PlainDesktopError(name, 1, 'raw message'));
      assert.match(text, next, `${action} ${name}`);
      assert.doesNotMatch(text, /raw message/);
    }
  }
  assert.match(backupProblem('open', new PlainDesktopError('BackupTooNew', 4102, '')), /newer Lectrice\. Update this app/);
  assert.match(backupProblem('save', new Error('no error of the registry')), /was not saved/);
});
