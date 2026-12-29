/** The page's process ended by itself, and the shell has loaded the page again. */
import { FakeAudio, sessionValues } from './harness/browser.ts';
import { beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { goingOnAfterEnd } from '../src/player/heardBookRules.ts';
import { bookOf, createServer, hold, openPlayerPage, quiet } from './harness/playerPage.ts';
import type { Page } from './harness/playerPage.ts';

const MINUTE_MS = 60_000;
let server: ReturnType<typeof createServer>;
beforeEach(() => { server = createServer(); });

/** Kite is read, two sentences after its place, and is on the screen. */
const readKite = async (t: TestContext): Promise<Page> => {
  const page = await openPlayerPage(t);
  await page.change({ book: 'kite' });
  await page.act(() => { page.store.togglePlay(); });
  await sentenceEnds(page);
  await sentenceEnds(page);
  assert.deepEqual(page.now(), ['kite', 'playing', 12]);
  return page;
};
const sentenceEnds = (page: Page) => page.act(() => { FakeAudio.current.dispatchEvent(new Event('ended')); });
const press = (page: Page) => page.act(() => { page.store.togglePlay(); });
const sleepOf = ({ seen }: Page) => [seen.playback?.sleep.choice, seen.playback?.sleep.minutesLeft];
const PAUSED = ['kite', 'paused', 12];
const PLAYING = ['kite', 'playing', 12];

for (const [name, hash] of [['its own page', '#/read/kite'], ['the library', '#/'], ['the page of another book', '#/read/lamp']] as const) {
  test(`it was read: the reading goes on by itself at the same sentence, on ${name}`, async (t) => {
    await (await readKite(t)).die();
    server.told.length = 0;
    const page = await openPlayerPage(t, hash);
    assert.deepEqual([page.now(), FakeAudio.current.paused, page.seen.message, page.seen.waiting], [PLAYING, false, null, null]);
    assert.equal(server.told.filter((line) => line.startsWith('audio'))[0], 'audio kite 12', 'no sentence is left out');
    await sentenceEnds(page);
    assert.deepEqual(page.now(), ['kite', 'playing', 13]);
  });
}

const QUIET_ENDS: [string, (page: Page) => Promise<unknown>][] = [
  ['it was paused', press],
  ['a note was being written', (page) => page.change({ isWriting: true })],
  ['a voice sample was heard', async (page) => {
    await page.change({ samples: 1 });
    await page.hear(0, 'heart');
  }],
  ['the page was loaded again on purpose', async () => window.dispatchEvent(new Event('pagehide'))],
];
for (const [name, before] of QUIET_ENDS) {
  test(`it stays paused, and Play goes on: ${name}`, async (t) => {
    const first = await readKite(t);
    await before(first);
    await first.die();
    const page = await openPlayerPage(t, '#/read/kite');
    assert.deepEqual([page.now(), FakeAudio.current.paused, page.seen.playback?.failure], [PAUSED, true, null]);
    await press(page);
    assert.deepEqual(page.now(), PLAYING);
  });
}

test('in a browser it stays paused: there the same signs stand in a doubled tab', async (t) => {
  await (await readKite(t)).die();
  const page = await openPlayerPage(t, '#/read/kite', { isInShell: false });
  assert.deepEqual(page.now(), PAUSED);
});

test('the sleep timer goes on with the time that was left, also when the reading waits for Play', async (t) => {
  let now = 0;
  t.mock.method(performance, 'now', () => now);
  for (const isRead of [true, false]) {
    server.places.clear();
    const first = await readKite(t);
    await first.act(() => first.seen.playback?.sleep.choose(15));
    now += 5 * MINUTE_MS;
    await sentenceEnds(first);
    if (!isRead) await press(first);
    await first.die();
    now = 0;
    const page = await openPlayerPage(t, '#/');
    assert.deepEqual([page.now(), sleepOf(page)], [['kite', isRead ? 'playing' : 'paused', 13], [15, 10]]);
    await page.die();
  }
});

test('the sleep timer has ended, or its last sentence fades: it stays paused, and the timer is off', async (t) => {
  let now = 0;
  t.mock.method(performance, 'now', () => now);
  for (const [isFading, place] of [[true, 13], [false, 14]] as const) {
    server.places.clear();
    const first = await readKite(t);
    await first.act(() => first.seen.playback?.sleep.choose(15));
    now += 15 * MINUTE_MS - 1000;
    // It lasts longer than the timer.
    await sentenceEnds(first);
    assert.equal(first.seen.playback?.sleep.isLastSentence, true);
    if (!isFading) await sentenceEnds(first);
    await first.die();
    const page = await openPlayerPage(t, '#/read/kite');
    assert.deepEqual([page.now(), sleepOf(page), FakeAudio.current.volume], [['kite', 'paused', place], ['off', null], 1]);
    await page.die();
  }
});

test('whoever does something else while the book is on its way is not interrupted by it', async (t) => {
  for (const does of ['opens another book', 'listens to another one'] as const) {
    server.places.clear();
    await (await readKite(t)).die();
    const { held, release } = hold();
    server.holds.set('open kite', held);
    const page = await openPlayerPage(t, '#/');
    if (does === 'opens another book') await page.change({ book: 'lamp' });
    else {
      server.holds.set('open lamp', new Promise(() => {}));
      await page.act(() => page.startBook({ documentId: 'lamp', isFinished: false }));
    }
    await page.act(release);
    assert.deepEqual(page.now(), PAUSED, does);
    server.holds.clear();
    await page.die();
  }
});

test('a note that is begun while the book is on its way comes first', async (t) => {
  await (await readKite(t)).die();
  const { held, release } = hold();
  server.holds.set('open kite', held);
  const page = await openPlayerPage(t, '#/read/lamp');
  await page.change({ isWriting: true });
  await page.act(release);
  assert.deepEqual(page.now(), PAUSED);
  await page.change({ isWriting: false });
  assert.deepEqual(page.now(), PLAYING);
});

test('no voice any more: it says so, and loads none by itself', async (t) => {
  quiet(t);
  await (await readKite(t)).die();
  server.engine = 'failed';
  const page = await openPlayerPage(t, '#/read/kite');
  assert.deepEqual([page.now(), page.seen.playback?.failure?.reason, FakeAudio.current.paused], [PAUSED, 'noVoice', true]);
});

test('the web view wants a press before any sound: plainly paused, without a fault, and Play works', async (t) => {
  quiet(t);
  const first = await readKite(t);
  await first.die();
  const { prototype } = FakeAudio;
  const refusal = t.mock.method(prototype, 'play', () => Promise.reject(new DOMException('No press.', 'NotAllowedError')));
  const page = await openPlayerPage(t, '#/read/kite');
  assert.ok(refusal.mock.callCount() > 0);
  assert.deepEqual([page.now(), page.seen.playback?.isWanted, page.seen.playback?.failure, page.seen.message], [PAUSED, false, null, null]);
  refusal.mock.restore();
  await press(page);
  assert.deepEqual([page.now(), FakeAudio.current.paused], [PLAYING, false]);
});

test('a page that ends again and again goes on twice, and is then left in peace', async (t) => {
  let page = await readKite(t);
  for (const status of ['playing', 'playing', 'paused']) {
    await page.die();
    page = await openPlayerPage(t, '#/read/kite');
    assert.deepEqual(page.now(), ['kite', status, 12]);
  }
  await press(page);
  await page.die();
  page = await openPlayerPage(t, '#/read/kite');
  assert.deepEqual(page.now(), PAUSED, 'also after another Play');
});

test('when the reading goes on after an end of the page', () => {
  const NOW = 100 * MINUTE_MS;
  const sign = (secondsAgo: number, isRead = true) => ({ at: NOW - secondsAgo * 1000, isRead, sleep: { choice: 'off', playedMs: 0 } as const });
  const never = { count: 0, lastAt: 0 };
  const twice = (minutesAgo: number) => ({ count: 2, lastAt: NOW - minutesAgo * MINUTE_MS });
  assert.deepEqual(goingOnAfterEnd(sign(5), never, NOW), { count: 1, lastAt: NOW });
  assert.deepEqual(goingOnAfterEnd(sign(119), { count: 1, lastAt: NOW - MINUTE_MS }, NOW), { count: 2, lastAt: NOW });
  assert.equal(goingOnAfterEnd(null, never, NOW), null);
  assert.equal(goingOnAfterEnd(sign(5, false), never, NOW), null);
  assert.equal(goingOnAfterEnd(sign(121), never, NOW), null, 'nobody expects a voice any more');
  assert.equal(goingOnAfterEnd(sign(-60), never, NOW), null, 'the clock was changed');
  assert.equal(goingOnAfterEnd(sign(5), twice(4.9), NOW), null);
  assert.deepEqual(goingOnAfterEnd(sign(5), twice(5), NOW), { count: 1, lastAt: NOW }, 'it lived for long');
});

for (const lastSign of ['7', '{}', '{"at":"x","isRead":true,"sleep":{"choice":15,"playedMs":0}}', '{"at":1,"isRead":true,"sleep":{"choice":15.5,"playedMs":0}}', '{"at":1,"isRead":true}']) {
  test(`what the window kept is never trusted: ${lastSign}`, async (t) => {
    server.texts.set('kite', bookOf('kite'));
    sessionValues.setItem('lectrice.heardBook', `{"documentId":"kite","wasPlayed":true,"lastSign":${lastSign}}`);
    const page = await openPlayerPage(t, '#/read/kite');
    assert.deepEqual([page.now(), sleepOf(page)], [['kite', 'paused', 10], ['off', null]]);
  });
}
