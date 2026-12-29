import { FakeAudio, storage } from './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { nothing, serve } from './harness/server.ts';
import { createSleepClock } from '../src/hooks/sleepClock.ts';
import type { PauseStyle } from '../src/utils/timeLeft.ts';
import type { OpenedDocument } from '../src/types/document.ts';

const app = await openApp();
after(() => app.close());
const { pausesSetting } = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');
const { usePlayback } = await app.load<typeof import('../src/hooks/usePlayback.ts')>('/src/hooks/usePlayback.ts');

const JUMPS = 30;
/** The sentence that is to be heard and the two after it. */
const WANTED = 3;

const book: OpenedDocument = {
  id: 'kite-book',
  title: 'The Kite',
  sourceFileName: 'kite.pdf',
  pageCount: 1,
  cleanerVersion: 1,
  pages: [],
  toc: [],
  blocks: [{ id: 0, kind: 'paragraph', pageIndex: 1, sentences: Array.from({ length: 200 }, (_, id) => ({ id, text: `Sentence number ${id}.`, pageIndex: 1 })) }],
  lastSentenceId: null,
  listenedAt: null,
};

interface Job { sentenceId: number; pauses: string | null; requestId: string | null; speak: () => void; }

/** As behind the desktop's bridge: the server never sees that the page gave up a request, it has to be told. */
let queue: Job[] = [];
/** How often it was told so. */
let cancels = 0;

beforeEach(() => {
  storage.clear();
  queue = [];
  cancels = 0;
  if (FakeAudio.current) Object.assign(FakeAudio.current, { touchedWhileOpening: 0, loads: 0 });
  serve(async ({ method, url, init }) => {
    const audio = /\/sentences\/(\d+)\/audio$/.exec(url.pathname);
    if (audio) {
      const sentenceId = Number(audio[1]);
      await new Promise<void>((speak) => { queue.push({ sentenceId, pauses: url.searchParams.get('pauses'), requestId: new Headers(init.headers).get('x-request-id'), speak }); });
      return { status: 200, body: `wav ${sentenceId}` };
    }
    const cancelled = method === 'DELETE' ? /\/api\/requests\/(\w+)$/.exec(url.pathname) : null;
    if (cancelled) {
      queue = queue.filter((job) => job.requestId !== cancelled[1]);
      cancels += 1;
    }
    return nothing;
  });
});

test('quick jumps leave nothing in the queue but what is still wanted', async (t) => {
  const props = { document: book, voiceId: 'heart', canPlay: true, sleepClock: createSleepClock(), onEngineUnavailable: () => {}, onVoiceUnknown: () => Promise.resolve(), onBookOutdated: () => Promise.resolve(), onSentenceLeftOut: () => {} };
  const hook = await renderHook(usePlayback, props);
  t.after(() => hook.unmount());
  await hook.after(() => hook.now.togglePlay());
  for (let jump = 1; jump <= JUMPS; jump += 1) await hook.after(() => hook.now.moveTo({ kind: 'jump', sentenceId: jump * 6 }));

  const last = JUMPS * 6;
  assert.ok(queue.length <= WANTED, `${queue.length} sentences wait to be made`);
  assert.deepEqual(queue.map((job) => job.sentenceId), [last]);
  await hook.after(() => queue.splice(0).forEach((job) => job.speak()));
  assert.deepEqual([hook.now.status, queue.map((job) => job.sentenceId)], ['playing', [last + 1, last + 2]]);
  const before = cancels;
  await hook.after(() => queue.splice(0).forEach((job) => job.speak()));
  await hook.after(() => hook.now.moveTo({ kind: 'jump', sentenceId: 0 }));
  assert.equal(cancels, before, 'what has been answered is not cancelled');
});

test('many quick changes of the pauses leave no old request behind, and the sentence that is heard goes on', async (t) => {
  const props = { document: book, voiceId: 'heart', canPlay: true, sleepClock: createSleepClock(), onEngineUnavailable: () => {}, onVoiceUnknown: () => Promise.resolve(), onBookOutdated: () => Promise.resolve(), onSentenceLeftOut: () => {} };
  const hook = await renderHook(usePlayback, props);
  t.after(() => hook.unmount());
  const wanted = () => queue.map(({ sentenceId, pauses }) => [sentenceId, pauses]);
  const pressAll = async () => {
    for (let press = 0; press < 20; press += 1) await hook.after(() => pausesSetting.set((['short', 'natural', 'long'] as PauseStyle[])[press % 3]));
  };
  // The sentence that is waited for is still being made.
  await hook.after(() => hook.now.togglePlay());
  await pressAll();
  assert.deepEqual(wanted(), [[0, 'natural']]);
  await hook.after(() => queue.splice(0).forEach((job) => job.speak()));
  assert.deepEqual([hook.now.status, FakeAudio.current.loads], ['playing', 1]);
  // It is heard, and the next two are being made.
  await pressAll();
  assert.deepEqual([wanted(), FakeAudio.current.loads, FakeAudio.current.paused], [[[1, 'natural'], [2, 'natural']], 1, false]);
  assert.equal(FakeAudio.current.touchedWhileOpening, 0);
});
