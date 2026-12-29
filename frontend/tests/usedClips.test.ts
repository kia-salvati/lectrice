import './harness/webKitGtk.ts';
import { FakeAudio } from './harness/browser.ts';
import { resolveObjectURL } from 'node:buffer';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { clipNamed, nameOf, sendClipsWithSound } from './harness/clips.ts';
import { openApp } from './harness/hooks.ts';

/** WebKitGTK: a clip that was heard never goes on itself. What is left of it is put in as a new one. */
sendClipsWithSound();
const app = await openApp();
after(() => app.close());
const { createClipPlayer } = await app.load<typeof import('../src/hooks/clipPlayer.ts')>('/src/hooks/clipPlayer.ts');

const SPEED_SETTLES_MS = 150;
const opened = () => new Promise((resolve) => { setImmediate(resolve); });

/** Two seconds of ten were heard. */
const playing = async (t: TestContext) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const player = createClipPlayer();
  const audio = FakeAudio.current;
  player.put(new Blob([clipNamed('one')]), () => { player.setRate(1); void player.play(); });
  await opened();
  audio.currentTime = 2;
  return { player, audio, wait: async (ms: number) => { t.mock.timers.tick(ms); await opened(); } };
};
const holds = async (audio: FakeAudio) => [audio.src === null ? null : await nameOf(resolveObjectURL(audio.src) as Blob), audio.clipSeconds, audio.playbackRate, audio.paused];

test('another speed: a moment later the rest is heard at that speed, and the old clip is let go', async (t) => {
  const { player, audio, wait } = await playing(t);
  const before = String(audio.src);
  player.setRate(1.5);
  await wait(SPEED_SETTLES_MS - 1);
  assert.deepEqual([await holds(audio), audio.loads], [['one', 10, 1, false], 1]);
  await wait(1);
  assert.deepEqual([await holds(audio), audio.loads, resolveObjectURL(before)], [['one', 8, 1.5, false], 2, undefined]);
});

test('eight presses in a row are heard as one change, after the last', async (t) => {
  const { player, audio, wait } = await playing(t);
  for (let press = 1; press <= 8; press += 1) {
    player.setRate(1 + press / 20);
    await wait(55);
  }
  assert.equal(audio.loads, 1);
  await wait(SPEED_SETTLES_MS);
  assert.deepEqual([await holds(audio), audio.loads], [['one', 8, 1.4, false], 2]);
});

test('faster and back again: nothing is heard of it', async (t) => {
  const { player, audio, wait } = await playing(t);
  player.setRate(1.05);
  player.setRate(1);
  await wait(1000);
  assert.deepEqual([await holds(audio), audio.loads], [['one', 10, 1, false], 1]);
});

test('Play after a pause plays the rest, at the speed that was picked meanwhile', async (t) => {
  const { player, audio, wait } = await playing(t);
  audio.pause();
  player.setRate(1.25);
  await wait(5000);
  assert.deepEqual([await holds(audio), audio.loads], [['one', 10, 1, true], 1]);
  void player.play();
  await opened();
  assert.deepEqual([await holds(audio), audio.loads], [['one', 8, 1.25, false], 2]);
  void player.play();
  assert.equal(audio.loads, 2, 'and a second one changes nothing');
});

test('a pause while the rest is being opened: it was heard, and Play goes on with it', async (t) => {
  const { player, audio, wait } = await playing(t);
  audio.opensByHand = true;
  audio.soundsAtOnce = false;
  player.setRate(1.5);
  await wait(SPEED_SETTLES_MS);
  audio.pause();
  assert.deepEqual([audio.currentTime, player.isHeard()], [0, true]);
  player.setRate(2);
  await wait(1000);
  audio.open();
  audio.opensByHand = false;
  await wait(1000);
  assert.deepEqual([await holds(audio), audio.loads], [['one', 8, 2, true], 2]);
  void player.play();
  await opened();
  assert.deepEqual([await holds(audio), audio.loads, audio.touchedWhileOpening], [['one', 8, 2, false], 3, 0]);
});

test('a clip whose end was told waits for the next one: another speed does not bring it back', async (t) => {
  const { player, audio, wait } = await playing(t);
  let ends = 0;
  player.listen({ onEnded: () => { ends += 1; }, onFailed: () => assert.fail() });
  audio.dispatchEvent(new Event('ended'));
  player.setRate(1.5);
  await wait(1000);
  assert.deepEqual([ends, audio.loads], [1, 1]);
  player.put(new Blob([clipNamed('two')]), () => { void player.play(); });
  await opened();
  assert.deepEqual(await holds(audio), ['two', 10, 1.5, false]);
});

for (const [name, told] of [['NotSupportedError', 1], ['AbortError', 0]] as const) {
  test(`a rest that the browser does not play: ${name}, which is ${told === 1 ? 'a failure' : 'only another clip or a pause'}`, async (t) => {
    const { player, audio, wait } = await playing(t);
    let failures = 0;
    player.listen({ onEnded: () => {}, onFailed: () => { failures += 1; } });
    audio.play = () => Promise.reject(new DOMException('no', name));
    player.setRate(1.5);
    await wait(SPEED_SETTLES_MS);
    assert.equal(failures, told);
  });
}

test('a clip that failed is not cut', async (t) => {
  const { player, audio, wait } = await playing(t);
  audio.dispatchEvent(new Event('error'));
  player.setRate(1.5);
  await wait(1000);
  audio.pause();
  await player.play();
  assert.equal(audio.loads, 1);
});
