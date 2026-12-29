import { FakeAudio, storage } from './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp } from './harness/hooks.ts';
import { parseVolumePercent } from '../src/utils/volume.ts';

storage.setItem('lectrice.volume', '35');
const app = await openApp();
after(() => app.close());
const { createClipPlayer } = await app.load<typeof import('../src/hooks/clipPlayer.ts')>('/src/hooks/clipPlayer.ts');
const { setFade, withSetVolume } = await app.load<typeof import('../src/hooks/loudness.ts')>('/src/hooks/loudness.ts');
const { volumeSetting } = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');

test('a stored volume is never silence, and one that makes no sense is the full one', () => {
  for (const [stored, percent] of [['5', 5], ['55', 55], ['100', 100], ['47', 45], ['6', 5], ['98', 100]] as const) assert.equal(parseVolumePercent(stored), percent, stored);
  for (const stored of [null, '', ' ', '0', '4', '-20', '101', '250', '1e2', '0.4', 'NaN', 'null', 'loud']) assert.equal(parseVolumePercent(stored), 100, String(stored));
});

test('after a restart every element speaks at the volume of before; each has a fade of its own', () => {
  const [book, sample] = [withSetVolume(createClipPlayer()).audio, withSetVolume(createClipPlayer()).audio];
  assert.deepEqual([book.volume, sample.volume, FakeAudio.current.volume], [0.35, 0.35, 0.35]);
  setFade(book, 0);
  volumeSetting.set(80);
  assert.deepEqual([book.volume, sample.volume], [0, 0.8]);
  setFade(book, 1);
  assert.equal(book.volume, 0.8);
});

test('the full volume is set, too, and not only left as it is: WebKitGTK would take the last one the system remembers', () => {
  volumeSetting.set(100);
  const player = createClipPlayer();
  const changes: number[] = [];
  let volume = player.audio.volume;
  Object.defineProperty(player.audio, 'volume', { get: () => volume, set: (next: number) => { if (next !== volume) changes.push(next); volume = next; } });
  withSetVolume(player);
  assert.deepEqual([changes.length > 0, volume], [true, 1]);
});

test('WebKitGTK tells a change back too late, and the element takes the volume of before: it is set again', (t) => {
  let clock = 5000;
  t.mock.method(performance, 'now', () => clock);
  volumeSetting.set(80);
  const { audio } = withSetVolume(createClipPlayer());
  const echo = (volume: number) => {
    audio.volume = volume;
    audio.dispatchEvent(new Event('volumechange'));
  };
  setFade(audio, 0.1);
  setFade(audio, 1);
  echo(0.08);
  assert.equal(audio.volume, 0.8, 'after a fade');
  echo(0.795);
  assert.equal(audio.volume, 0.795, 'rounded by the sound server');

  volumeSetting.set(40);
  clock += 900;
  echo(0.45);
  assert.equal(audio.volume, 0.4, 'after a pull at the slider');

  clock += 200;
  echo(0.2);
  assert.equal(audio.volume, 0.2, "later it is somebody at the computer's own volume control");
});
