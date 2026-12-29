import { FakeAudio, storage } from './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, nothing, refused, serve } from './harness/server.ts';
import { createSleepClock } from '../src/hooks/sleepClock.ts';
import type { Correction } from '../src/types/correction.ts';
import type { OpenedDocument } from '../src/types/document.ts';

const app = await openApp();
after(() => app.close());
const { correctionsRestored, loadCorrections, switchCorrection, useCorrections, useCorrectionsVersion } = await app.load<typeof import('../src/hooks/corrections.ts')>('/src/hooks/corrections.ts');
const { usePlayback } = await app.load<typeof import('../src/hooks/usePlayback.ts')>('/src/hooks/usePlayback.ts');

const entry = (id: string, on = true): Correction => ({ id, kind: 'rule', name: id, explanation: '', examples: [{ written: 'vs.', spoken: 'versus' }], on });
const FULL = refused('StorageFull', 4004, "There isn't enough free space.", 507);

const server = {
  on: new Map<string, boolean>(),
  told: [] as string[],
  audio: [] as number[],
  refusal: null as ReturnType<typeof refused> | null,
  /** The answers to a switch and to the list wait for these. */
  switching: Promise.resolve(),
  listing: Promise.resolve(),
};
beforeEach(() => {
  storage.clear();
  Object.assign(server, { on: new Map([['rulers', true], ['money', true]]), told: [], audio: [], refusal: null, switching: Promise.resolve(), listing: Promise.resolve() });
  serve(async ({ method, url, init }) => {
    const { pathname } = url;
    if (pathname === '/api/corrections') {
      server.told.push('list');
      const items = [...server.on].map(([id, on]) => entry(id, on));
      await server.listing;
      return json({ items });
    }
    const id = /^\/api\/corrections\/([\w-]+)$/.exec(pathname)?.[1];
    if (id !== undefined) {
      assert.equal(method, 'PUT');
      const { on } = JSON.parse(String(init.body)) as { on: boolean };
      server.told.push(`${id} ${on ? 'on' : 'off'}`);
      await server.switching;
      if (server.refusal) return server.refusal;
      if (!server.on.has(id)) return refused('CorrectionNotFound', 2004, 'Correction not found.', 404);
      server.on.set(id, on);
      return json(entry(id, on));
    }
    const sentence = /\/sentences\/(\d+)\/audio$/.exec(pathname)?.[1];
    if (sentence === undefined) return nothing;
    server.audio.push(Number(sentence));
    return { status: 200, body: 'wav' };
  });
});

const later = () => {
  let resolve = () => {};
  const promise = new Promise<void>((done) => { resolve = done; });
  return { promise, resolve };
};

/** The page with the list. The version counts from when it was opened. */
const openList = async (t: TestContext) => {
  t.mock.method(console, 'error', () => {});
  const hook = await renderHook(useCorrections, undefined);
  t.after(() => hook.unmount());
  const before = hook.now.version;
  return {
    act: hook.after,
    press: (id: string, on: boolean) => hook.after(() => switchCorrection(id, on)),
    get now() { return hook.now; },
    get off() { return hook.now.items?.filter(({ on }) => !on).map(({ id }) => id); },
    get changes() { return hook.now.version - before; },
  };
};

test('a list that cannot be read says so, and is there after another try', async (t) => {
  const listed = serverFails();
  const page = await openList(t);
  assert.deepEqual([page.now.items, page.now.hasFailed], [null, true]);
  listed();
  await page.act(() => void loadCorrections());
  assert.deepEqual([page.now.items?.map(({ id }) => id), page.now.hasFailed, page.changes], [['rulers', 'money'], false, 0]);
});

const serverFails = () => {
  const { fetch } = globalThis;
  globalThis.fetch = () => Promise.reject(new TypeError('no connection'));
  return () => { globalThis.fetch = fetch; };
};

test('a switch shows at once; other words count once the server has it', async (t) => {
  const page = await openList(t);
  const answer = later();
  server.switching = answer.promise;
  await page.press('rulers', false);
  assert.deepEqual([page.off, page.changes], [['rulers'], 0]);
  await page.act(answer.resolve);
  assert.deepEqual([page.off, page.changes, server.on.get('rulers'), page.now.refused], [['rulers'], 1, false, null]);
});

test('a switch that is refused goes back and says why, until the next press', async (t) => {
  const page = await openList(t);
  server.refusal = FULL;
  await page.press('rulers', false);
  assert.deepEqual([page.off, page.now.refused, page.changes], [[], { id: 'rulers', message: "There isn't enough free space." }, 0]);
  server.refusal = null;
  await page.press('rulers', false);
  assert.deepEqual([page.off, page.now.refused, page.changes], [['rulers'], null, 1]);
});

test('no server: the switch goes back with a message, and the list stays', async (t) => {
  const page = await openList(t);
  const comesBack = serverFails();
  await page.press('money', false);
  assert.deepEqual([page.off, page.now.refused?.id, page.now.items?.length], [[], 'money', 2]);
  comesBack();
});

test('an entry that the server does not have any more goes from the list', async (t) => {
  const page = await openList(t);
  server.on.delete('money');
  await page.press('money', false);
  assert.deepEqual(page.now.items?.map(({ id }) => id), ['rulers']);
});

test('quick presses: one request at a time, and the last press counts', async (t) => {
  const page = await openList(t);
  const answer = later();
  server.switching = answer.promise;
  server.told = [];
  for (let press = 0; press < 11; press += 1) await page.press('rulers', press % 2 === 1);
  await page.press('money', false);
  assert.deepEqual(server.told, ['rulers off', 'money off']);
  await page.act(answer.resolve);
  assert.deepEqual([server.told, page.off, [...server.on.values()]], [['rulers off', 'money off'], ['rulers', 'money'], [false, false]]);
  await page.press('rulers', true);
  await page.press('money', true);
  server.told = [];
  const slow = later();
  server.switching = slow.promise;
  await page.press('rulers', false);
  await page.press('rulers', true);
  await page.act(slow.resolve);
  assert.deepEqual([server.told, page.off, server.on.get('rulers')], [['rulers off', 'rulers on'], [], true]);
});

test('pressed back before the refusal comes: nothing to tell', async (t) => {
  const page = await openList(t);
  const answer = later();
  Object.assign(server, { switching: answer.promise, refusal: FULL });
  await page.press('rulers', false);
  await page.press('rulers', true);
  await page.act(answer.resolve);
  assert.deepEqual([page.off, page.now.refused], [[], null]);
});

test('a list from before a switch does not turn it back', async (t) => {
  const page = await openList(t);
  const answer = later();
  server.listing = answer.promise;
  await page.act(() => void loadCorrections());
  await page.press('rulers', false);
  await page.act(answer.resolve);
  assert.deepEqual([page.off, server.on.get('rulers')], [['rulers'], false]);
});

test('after a restore the list is asked for again, and other words count also where nobody has seen it', async (t) => {
  const page = await openList(t);
  server.on.set('money', false);
  await page.act(correctionsRestored);
  assert.deepEqual(page.off, ['money']);
  assert.ok(page.changes > 0);
});

const book: OpenedDocument = {
  id: 'kite', title: 'The Kite', sourceFileName: 'kite.pdf', pageCount: 1, cleanerVersion: 1, pages: [], toc: [], lastSentenceId: null, listenedAt: null,
  blocks: [{ id: 0, kind: 'paragraph', pageIndex: 1, sentences: Array.from({ length: 20 }, (_, id) => ({ id, text: `Sentence number ${id}.`, pageIndex: 1 })) }],
};

test('a switch while a book is read: the sentence goes on, and the clips that wait are asked for again, once', async (t) => {
  const page = await openList(t);
  const reader = await renderHook(usePlayback, { document: book, voiceId: 'heart', canPlay: true, sleepClock: createSleepClock(), onEngineUnavailable: () => {}, onVoiceUnknown: () => Promise.resolve(), onBookOutdated: () => Promise.resolve(), onSentenceLeftOut: () => {} });
  t.after(() => reader.unmount());
  await reader.after(() => reader.now.togglePlay());
  const { loads } = FakeAudio.current;
  assert.deepEqual(server.audio, [0, 1, 2]);
  await page.press('rulers', false);
  assert.deepEqual([server.audio, reader.now.status, FakeAudio.current.loads, FakeAudio.current.paused], [[0, 1, 2, 1, 2], 'playing', loads, false]);
  server.refusal = FULL;
  await page.press('money', false);
  assert.deepEqual(server.audio, [0, 1, 2, 1, 2], 'a refused switch changes no words');
});

test('whoever only listens hears of it, too', async (t) => {
  const listener = await renderHook(useCorrectionsVersion, undefined);
  t.after(() => listener.unmount());
  const before = listener.now;
  await listener.after(correctionsRestored);
  assert.notEqual(listener.now, before);
});
