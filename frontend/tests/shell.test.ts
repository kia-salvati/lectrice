import './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { nothing, serve } from './harness/server.ts';
import type { DesktopCommands, OpenedFile, OpenedFiles } from '../src/desktop/commands/types.ts';
import type { ImportResult } from '../src/types/api.ts';

const app = await openApp();
after(() => app.close());
const { openedFileSources } = await app.load<typeof import('../src/desktop/openedFileSource.ts')>('/src/desktop/openedFileSource.ts');
const { useOpenedFiles } = await app.load<typeof import('../src/desktop/hooks/useOpenedFiles.ts')>('/src/desktop/hooks/useOpenedFiles.ts');
const { useListeningState } = await app.load<typeof import('../src/desktop/hooks/useListeningState.ts')>('/src/desktop/hooks/useListeningState.ts');
const { stayAwakeSetting } = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');
const { DesktopError } = await app.load<typeof import('../src/desktop/commands/errors.ts')>('/src/desktop/commands/errors.ts');
const { importErrorCopy } = await app.load<typeof import('../src/components/ImportReport/importErrorCopy.ts')>('/src/components/ImportReport/importErrorCopy.ts');


const file = (name: string): OpenedFile => ({ token: `token of ${name}`, name, sizeBytes: 9 });
const cancelled: string[] = [];
beforeEach(() => {
  cancelled.length = 0;
  serve(({ method, url }) => {
    assert.equal(method, 'DELETE');
    cancelled.push(url.pathname.replace('/api/requests/', ''));
    return nothing;
  });
});

test('an opened file is added by its token, and its book comes back', async () => {
  const asked: [string, string][] = [];
  const commands = { importOpenedFile: async (token: string, requestId: string) => {
    asked.push([token, requestId]);
    return { document: { id: 'bird-book' }, alreadyInLibrary: false } as ImportResult;
  } } as unknown as DesktopCommands;
  const source = openedFileSources(commands, [file('birds.pdf')])[0];
  assert.deepEqual([source.name, await source.load(new AbortController().signal)], ['birds.pdf', { documentId: 'bird-book', wasThere: false }]);
  assert.equal(asked[0][0], 'token of birds.pdf');
  assert.match(asked[0][1], /^[a-zA-Z0-9-]{1,64}$/);
  assert.deepEqual(cancelled, []);
});

test('leaving it cancels it on the shell under the same id, and ends as aborted', async () => {
  let id = '';
  const commands = { importOpenedFile: (_: string, requestId: string) => {
    id = requestId;
    return new Promise(() => {});
  } } as unknown as DesktopCommands;
  const controller = new AbortController();
  const loading = openedFileSources(commands, [file('birds.pdf')])[0].load(controller.signal);
  controller.abort();
  await assert.rejects(loading, (cause: unknown) => cause instanceof DOMException && cause.name === 'AbortError');
  assert.deepEqual(cancelled, [id]);
});

test('failures read as they do for a dropped file', async () => {
  const bodyFor = async (name: ConstructorParameters<typeof DesktopError>[0]) => {
    const commands = { importOpenedFile: () => Promise.reject(new DesktopError(name, 1, 'plain message')) } as unknown as DesktopCommands;
    const cause = await openedFileSources(commands, [file('x.pdf')])[0].load(new AbortController().signal).then(() => assert.fail('must fail'), (error: unknown) => error);
    return importErrorCopy(cause as Parameters<typeof importErrorCopy>[0]).body;
  };
  assert.match(await bodyFor('FileUnreadable'), /moved, renamed or deleted/);
  assert.match(await bodyFor('UploadMissingFile'), /has no content/);
  assert.match(await bodyFor('UploadTooLarge'), /bigger than 200 MB/);
  assert.match(await bodyFor('PdfInvalid'), /damaged, or not really a PDF/);
  assert.match(await bodyFor('PdfNoText'), /scanned document/);
  assert.equal(await bodyFor('Internal'), 'plain message');
});

test('files that are not wanted are given back to the shell, all of one moment in one go', async () => {
  const dropped: string[][] = [];
  const commands = { dropOpenedFiles: async (tokens: string[]) => { dropped.push(tokens); } } as unknown as DesktopCommands;
  const [first, second, third] = openedFileSources(commands, [file('a.pdf'), file('b.pdf'), file('c.pdf')]);
  first.letGo?.();
  third.letGo?.();
  await Promise.resolve();
  second.letGo?.();
  await Promise.resolve();
  assert.deepEqual(dropped, [['token of a.pdf', 'token of c.pdf'], ['token of b.pdf']]);
});

const opened = (names: string[], leftOut = 0): OpenedFiles => ({ files: names.map(file), leftOut });

const shell = (batches: OpenedFiles[]) => {
  let listener: (() => void) | null = null;
  const commands = {
    takeOpenedFiles: async () => batches.shift() ?? opened([]),
    onOpenedFiles: (heard: () => void) => {
      listener = heard;
      return () => { listener = null; };
    },
  } as unknown as DesktopCommands;
  return { commands, tell: () => listener?.() };
};

const openWindow = async (t: TestContext, batches: OpenedFiles[]) => {
  const heard: (string | number)[][] = [];
  const { commands, tell } = shell(batches);
  const hook = await renderHook((onOpened: (opened: OpenedFiles) => void) => useOpenedFiles(commands, onOpened), ({ files, leftOut }) => { heard.push([...files.map(({ name }) => name), leftOut]); });
  t.after(() => hook.unmount());
  return { hook, heard, tell };
};

test('files that waited before the page was there are taken at the start, and later ones with each event', async (t) => {
  const batches = [opened(['a.pdf']), opened(['b.pdf', 'c.pdf']), opened([], 7)];
  const { hook, heard, tell } = await openWindow(t, batches);
  assert.deepEqual(heard, [['a.pdf', 0]]);
  for (let events = 0; events < 3; events += 1) await hook.after(() => tell());
  assert.deepEqual(heard, [['a.pdf', 0], ['b.pdf', 'c.pdf', 0], [7]], 'an empty answer opens nothing; files that were only left out are told');
});

test('the shell hears at once when listening starts, ends or the switch changes, and every 20 seconds meanwhile', async (t) => {
  t.mock.timers.enable({ apis: ['setInterval'] });
  const told: string[] = [];
  const commands = { listeningState: async ({ playing, stayAwake }: { playing: boolean; stayAwake: boolean }) => { told.push(`${playing} ${stayAwake}`); } } as unknown as DesktopCommands;
  const hook = await renderHook((playing: boolean) => useListeningState(commands, playing), false);
  t.after(() => hook.unmount());
  await hook.after(() => t.mock.timers.tick(60_000));
  assert.deepEqual(told, ['false true'], 'silent while nothing plays');
  await hook.rerender(true);
  await hook.after(() => t.mock.timers.tick(40_000));
  assert.deepEqual(told.slice(1), ['true true', 'true true', 'true true']);
  await hook.after(() => stayAwakeSetting.set('off'));
  assert.equal(told.at(-1), 'true false');
  await hook.rerender(false);
  assert.equal(told.at(-1), 'false false');
  const count = told.length;
  await hook.after(() => t.mock.timers.tick(60_000));
  assert.equal(told.length, count);
});
