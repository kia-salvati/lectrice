import { FakeAudio, storage } from './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import type { DesktopCommands } from '../src/desktop/commands/types.ts';
import type { OpenedDocument } from '../src/types/document.ts';

const app = await openApp();
after(() => app.close());
const { paperSetting } = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');
const { useAudioElement } = await app.load<typeof import('../src/hooks/useAudioElement.ts')>('/src/hooks/useAudioElement.ts');
const store = await app.load<typeof import('../src/player/playerStore.ts')>('/src/player/playerStore.ts');
const { whenVoiceHasRoom } = await app.load<typeof import('../src/player/voiceRoom.ts')>('/src/player/voiceRoom.ts');
const { useWindowTheme } = await app.load<typeof import('../src/desktop/hooks/useWindowTheme.ts')>('/src/desktop/hooks/useWindowTheme.ts');

const BOOK = { id: 'kites', title: 'The Kite Makers', pageCount: 1, blocks: [], toc: [], lastSentenceId: null } as unknown as OpenedDocument;
const nothing = () => {};

/** The desktop page with a book of 100 sections that is heard: two seconds to lay it out. The clip in the element has ten. */
const openPage = async (t: TestContext) => {
  storage.clear();
  paperSetting.set('light');
  t.mock.method(document, 'querySelectorAll', () => Array(100));
  const told: string[] = [];
  const commands = { windowTheme: async (theme: string) => { told.push(theme); } } as unknown as DesktopCommands;
  t.mock.timers.enable({ apis: ['setInterval', 'setTimeout'] });
  let clock = 0;
  t.mock.method(performance, 'now', () => clock);
  const hook = await renderHook(() => {
    useAudioElement({ rate: 1, onOpened: nothing, onEnded: nothing, onUnplayable: nothing });
    useWindowTheme(commands);
    return store.usePlayer(({ heard }) => heard);
  }, undefined);
  await hook.after(() => { store.listenTo(BOOK); });
  const tell = (status: 'playing' | 'paused') => hook.after(() => store.tellPlayback(hook.now!.key, { status, isWaiting: () => false, begin: nothing, sleep: { isLastSentence: false } } as unknown as Parameters<typeof store.tellPlayback>[1]));
  t.after(async () => {
    await tell('paused');
    await hook.unmount();
  });
  const audio = FakeAudio.current;
  Object.assign(audio, { paused: false, currentTime: 0, duration: 10, playbackRate: 1 });
  return { hook, told, tell, audio, pass: (ms: number) => hook.after(() => { clock += ms; t.mock.timers.tick(ms); }) };
};

test('while nobody listens the window follows the paper after the page, and Cream is a light one', async (t) => {
  const { hook, told, pass } = await openPage(t);
  assert.deepEqual(told, ['light']);
  await hook.after(() => paperSetting.set('strongDark'));
  assert.deepEqual(told, ['light']);
  await pass(100);
  await hook.after(() => paperSetting.set('black'));
  await pass(100);
  await hook.after(() => paperSetting.set('cream'));
  await pass(100);
  assert.deepEqual(told, ['light', 'dark', 'light']);
});

test('while somebody listens it waits for a sentence with room for the work', async (t) => {
  const { hook, told, tell, audio, pass } = await openPage(t);
  await tell('playing');
  Object.assign(audio, { currentTime: 9 });
  await hook.after(() => paperSetting.set('dark'));
  await pass(200);
  audio.paused = true;
  await pass(200);
  assert.deepEqual(told, ['light'], 'near its end, and between two clips');
  Object.assign(audio, { paused: false, currentTime: 7, playbackRate: 2 });
  await pass(60_000);
  assert.deepEqual(told, ['light'], '3 s at double speed are too short, however long it takes');
  Object.assign(audio, { currentTime: 0 });
  await pass(50);
  await pass(50);
  assert.deepEqual(told, ['light', 'dark'], 'once');
});

test('a pause ends the waiting, and a paper that is taken back in time is no change', async (t) => {
  const { hook, told, tell, audio, pass } = await openPage(t);
  await tell('playing');
  Object.assign(audio, { currentTime: 9.5 });
  await hook.after(() => paperSetting.set('dark'));
  await pass(200);
  await hook.after(() => paperSetting.set('light'));
  await tell('paused');
  await pass(200);
  assert.deepEqual(told, ['light']);
  await tell('playing');
  await hook.after(() => paperSetting.set('dark'));
  await pass(200);
  assert.deepEqual(told, ['light']);
  await tell('paused');
  await pass(50);
  assert.deepEqual(told, ['light', 'dark']);
});

test('in a short book there is always room', async (t) => {
  const { tell, audio } = await openPage(t);
  t.mock.method(document, 'querySelectorAll', () => Array(5));
  await tell('playing');
  Object.assign(audio, { currentTime: 9.8 });
  let done = 0;
  whenVoiceHasRoom(() => { done += 1; });
  assert.equal(done, 1);
});

test('what somebody waits for takes the beginning of a short sentence after a while', async (t) => {
  const { tell, audio, pass } = await openPage(t);
  await tell('playing');
  Object.assign(audio, { duration: 1, currentTime: 0.1 });
  let done = 0;
  whenVoiceHasRoom(() => { done += 1; }, 10_000);
  await pass(50);
  await pass(10_000);
  audio.currentTime = 0.5;
  await pass(50);
  assert.equal(done, 0, 'in the middle of one');
  audio.currentTime = 0.02;
  await pass(50);
  await pass(50);
  assert.equal(done, 1);
});
