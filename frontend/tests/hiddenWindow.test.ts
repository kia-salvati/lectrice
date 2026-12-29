import { FakeAudio } from './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp } from './harness/hooks.ts';

const app = await openApp();
after(() => app.close());
const { createClipPlayer } = await app.load<typeof import('../src/hooks/clipPlayer.ts')>('/src/hooks/clipPlayer.ts');

const opened = () => new Promise((resolve) => { setImmediate(resolve); });

/** A clock of our own. `everyMs`: a browser may run the timers of a hidden window only so often. */
const clockWithTimers = (t: TestContext, everyMs: number) => {
  let now = 0;
  let lastId = 0;
  const timers = new Map<number, { at: number; run: () => void }>();
  t.mock.method(performance, 'now', () => now);
  t.mock.method(globalThis, 'setTimeout', ((run: () => void, ms = 0) => {
    lastId += 1;
    timers.set(lastId, { at: Math.ceil((now + ms) / everyMs) * everyMs, run });
    return lastId;
  }) as never);
  t.mock.method(globalThis, 'clearTimeout', ((id: number) => { timers.delete(id); }) as never);
  return {
    now: () => now,
    sleep: (ms: number) => { now += ms; },
    /** Until the next timer has run. */
    goOn: () => {
      const [id, timer] = [...timers].reduce((first, other) => (other[1].at < first[1].at ? other : first));
      timers.delete(id);
      now = Math.max(now, timer.at);
      timer.run();
    },
  };
};

/** A clip that stands so many seconds before its end, and the moment when the player says that it is over. */
const standing = async (t: TestContext, { left, everyMs }: { left: number; everyMs: number }) => {
  t.mock.method(console, 'warn', () => {});
  const clock = clockWithTimers(t, everyMs);
  const player = createClipPlayer();
  const audio = FakeAudio.current;
  let overAt: number | null = null;
  player.listen({ onEnded: () => { overAt ??= clock.now(); }, onFailed: () => assert.fail('it is over, and has not failed') });
  player.put(new Blob(['a clip']), () => { void player.play(); });
  await opened();
  audio.currentTime = audio.duration - left;
  audio.stands = true;
  return { clock, overAt: () => overAt };
};

for (const { left, everyMs, withinMs, window } of [
  { left: 0.065, everyMs: 1, withinMs: 300, window: 'a window that is seen' },
  { left: 0.3, everyMs: 1, withinMs: 1100, window: 'a window that is seen' },
  { left: 0.065, everyMs: 1000, withinMs: 2000, window: 'a hidden window, a timer once a second' },
  { left: 0.3, everyMs: 1000, withinMs: 3000, window: 'a hidden window, a timer once a second' },
]) {
  test(`${window}: a clip that stands ${left} s before its end is over after ${withinMs} ms at most`, async (t) => {
    const { clock, overAt } = await standing(t, { left, everyMs });
    clock.goOn();
    const stoodFrom = clock.now();
    while (overAt() === null && clock.now() < stoodFrom + 20_000) clock.goOn();
    assert.ok(overAt() !== null && Number(overAt()) - stoodFrom <= withinMs, `${overAt()} - ${stoodFrom}`);
  });
}

test('a computer that slept while a word near the end was heard: the clip is not over at the first look after it', async (t) => {
  const { clock, overAt } = await standing(t, { left: 0.3, everyMs: 1 });
  clock.goOn();
  clock.goOn();
  clock.sleep(3_600_000);
  clock.goOn();
  assert.equal(overAt(), null);
  FakeAudio.current.stands = false;
  for (let look = 0; look < 100; look += 1) clock.goOn();
  assert.equal(overAt(), null, 'and the sound goes on');
});
