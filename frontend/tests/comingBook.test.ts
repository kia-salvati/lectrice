import { pressMediaKey } from './harness/browser.ts';
import { test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { bookOf, createServer, hold, openPlayerPage } from './harness/playerPage.ts';
import type { Page } from './harness/playerPage.ts';

/** The library. ▶ is pressed at the lamp, an old book that is cleaned again first; `arrives` is the end of that. */
const openWithLampComing = async (t: TestContext, before: (page: Page) => Promise<unknown> = () => Promise.resolve()) => {
  const server = createServer();
  const { held, release } = hold();
  const page = await openPlayerPage(t);
  await before(page);
  server.holds.set('open lamp', held);
  await page.act(() => page.startBook({ documentId: 'lamp', isFinished: false }));
  return { server, page, arrives: () => page.act(release) };
};
const readKite = async (page: Page) => {
  await page.change({ book: 'kite' });
  await page.act(() => { page.store.togglePlay(); });
  assert.deepEqual(page.now(), ['kite', 'playing', 10]);
};

test('it arrives while a note is written: it waits, counts as played, and is read after the note', async (t) => {
  const { page, arrives } = await openWithLampComing(t);
  await page.change({ book: 'kite' });
  await page.change({ isWriting: true });
  await arrives();
  assert.deepEqual([page.now(), page.audio().paused], [['lamp', 'paused', 10], true]);
  assert.equal(page.small()?.state, 'waiting', 'its player is there, under the note');
  // Another book is only shown meanwhile, because this one is in use.
  await page.act(() => { page.store.showBook(bookOf('boat')); });
  assert.equal(page.seen.heard, 'lamp');
  await page.change({ isWriting: false });
  assert.deepEqual(page.now(), ['lamp', 'playing', 10]);
});

test('it arrives while the book that is read waits for a note: that one gives way, with its message, and nobody speaks', async (t) => {
  const { page, arrives } = await openWithLampComing(t, readKite);
  await page.change({ isWriting: true });
  await arrives();
  assert.deepEqual([page.now(), page.audio().paused, page.seen.waiting], [['lamp', 'paused', 10], true, 'kite']);
  await page.change({ isWriting: false });
  assert.deepEqual(page.now(), ['lamp', 'playing', 10]);
});

test('it is the book in which the note is written: it waits, too', async (t) => {
  const { page, arrives } = await openWithLampComing(t);
  await page.change({ book: 'kite', isWriting: true });
  // Its page has the text from a load of its own.
  await page.act(() => { page.store.showBook(bookOf('lamp')); });
  await arrives();
  assert.deepEqual([page.now(), page.audio().paused], [['lamp', 'paused', 10], true]);
  await page.change({ isWriting: false });
  assert.deepEqual(page.now(), ['lamp', 'playing', 10]);
});

test('a note that is begun before the voices are there holds the book for which Play was pressed', async (t) => {
  const server = createServer();
  const { held, release } = hold();
  server.holds.set('voices', held);
  const page = await openPlayerPage(t);
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  await page.change({ book: 'lamp', isWriting: true });
  await page.act(release);
  assert.deepEqual([page.now(), page.audio().paused], [['lamp', 'paused', 10], true]);
  await page.change({ isWriting: false });
  assert.deepEqual(page.now(), ['lamp', 'playing', 10]);
});

for (const what of ['health', 'voices']) {
  test(`Play before it is known whether there is a voice (${what}): a look at another book doesn't take the wish back, a pause does`, async (t) => {
    const server = createServer();
    const { held, release } = hold();
    server.holds.set(what, held);
    const page = await openPlayerPage(t);
    await page.act(() => { page.store.listenTo(bookOf('lamp')); });
    await page.change({ book: 'kite' });
    assert.deepEqual(page.now(), ['lamp', 'preparing', 10]);
    await page.act(() => { page.store.togglePlay(); });
    assert.deepEqual(page.now(), ['lamp', 'paused', 10]);
    await page.act(() => { page.store.togglePlay(); });
    await page.act(release);
    assert.deepEqual(page.now(), ['lamp', 'playing', 10]);
  });
}

test('whoever presses Play over an open note is not made to wait', async (t) => {
  createServer();
  const page = await openPlayerPage(t);
  await readKite(page);
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  await page.change({ isWriting: true });
  await page.act(() => page.store.goBackToWaiting());
  assert.deepEqual(page.now(), ['kite', 'playing', 10]);
});

for (const { waits, during } of [{ waits: 'a note', during: { isWriting: true } }, { waits: 'a voice sample', during: { samples: 1 } }]) {
  test(`a text that is made again while the book waits for ${waits}: the reading goes on after it, at the place the server moved`, async (t) => {
    const server = createServer();
    const page = await openPlayerPage(t);
    await readKite(page);
    await page.change(during);
    if (during.samples) await page.hear(0, 'bella');
    server.texts.set('kite', bookOf('kite', {}, 'Line'));
    server.places.set('kite', 14);
    await page.act(() => page.readBookAgain('kite'));
    assert.deepEqual(page.now(), ['kite', 'paused', 14]);
    if (during.samples) await page.hear(0, 'bella');
    else await page.change({ isWriting: false });
    assert.deepEqual(page.now(), ['kite', 'playing', 14]);
  });
}

test('a book that was paused stays paused after the note, also with another text', async (t) => {
  const server = createServer();
  const page = await openPlayerPage(t);
  await page.change({ book: 'kite', isWriting: true });
  server.texts.set('kite', bookOf('kite', {}, 'Line'));
  await page.act(() => page.readBookAgain('kite'));
  await page.change({ isWriting: false });
  assert.equal(page.seen.playback?.status, 'paused');
});

/** The pill has `playback.togglePlay`, the banner's "Try again" `playback.play`, and the media keys are the playback's own. */
const PRESSES: [string, (page: Page) => Promise<void>][] = [
  ['Play in the pill of its page', (page) => page.act(() => page.seen.playback?.togglePlay())],
  ['"Try again"', (page) => page.act(() => page.seen.playback?.play())],
  ['the media key', (page) => page.act(() => pressMediaKey('play'))],
  ['Space, or Play in the small player', (page) => page.act(() => { page.store.togglePlay(); })],
];
for (const [name, press] of PRESSES) {
  test(`${name} at another book gives it up`, async (t) => {
    const { page, arrives } = await openWithLampComing(t);
    await page.change({ book: 'kite' });
    await press(page);
    await arrives();
    assert.deepEqual(page.now(), ['kite', 'playing', 10]);
  });
}

test('"Go back to it" gives it up', async (t) => {
  const { page, arrives } = await openWithLampComing(t, async (shown) => {
    await readKite(shown);
    await shown.act(() => { shown.store.listenTo(bookOf('boat')); });
  });
  await page.act(() => page.store.goBackToWaiting());
  await arrives();
  assert.deepEqual(page.now(), ['kite', 'playing', 10]);
});

test('"Start again" gives it up', async (t) => {
  const { page, arrives } = await openWithLampComing(t, async (shown) => {
    await readKite(shown);
    await shown.act(() => shown.seen.playback?.moveTo({ kind: 'jump', sentenceId: 59 }));
    await shown.act(() => { shown.audio().dispatchEvent(new Event('ended')); });
  });
  await page.act(() => page.store.startAgain());
  await arrives();
  assert.deepEqual(page.now(), ['kite', 'playing', 0]);
});

const KEEPS_COMING: [string, (page: Page) => Promise<unknown>][] = [
  ['a sentence is pressed in the book that is read', (page) => page.act(() => page.seen.playback?.moveTo({ kind: 'jump', sentenceId: 30 }))],
  ['it is paused', (page) => page.act(() => { page.store.togglePlay(); })],
  ['a note is written and closed', async (page) => {
    await page.change({ isWriting: true });
    await page.change({ isWriting: false });
  }],
  ['a voice sample is heard to its end', async (page) => {
    await page.change({ samples: 1 });
    await page.hear(0, 'bella');
    await page.act(() => { page.audio().dispatchEvent(new Event('ended')); });
  }],
  ['its text is made again', (page) => page.act(() => page.readBookAgain('kite'))],
  ['another book is opened to look at it', (page) => page.change({ book: 'boat' })],
];
for (const [name, happens] of KEEPS_COMING) {
  test(`the book before is read on until it is there, and it comes also when ${name}`, async (t) => {
    const { server, page, arrives } = await openWithLampComing(t, readKite);
    server.texts.set('kite', bookOf('kite', {}, 'Line'));
    await happens(page);
    assert.equal(page.seen.heard, 'kite');
    await arrives();
    assert.deepEqual(page.now(), ['lamp', 'playing', 10]);
  });
}
