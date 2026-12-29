import './harness/browser.ts';
import { test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { createServer, openPlayerPage, quiet, refused } from './harness/playerPage.ts';

/** The list of voices in the ⋯ panel (0), and "Hear it" in the settings that were opened over it with Ctrl + , (1). The book is read. */
const openBoth = async (t: TestContext) => {
  const server = createServer();
  const page = await openPlayerPage(t);
  await page.change({ book: 'kite' });
  await page.act(() => { page.store.togglePlay(); });
  const book = page.audio();
  await page.change({ samples: 2 });
  const samples = page.audio();
  assert.notEqual(samples, book);
  return {
    server, page, samples,
    ends: () => page.act(() => { samples.dispatchEvent(new Event('ended')); }),
    /** What each of the two shows, and who speaks. */
    get now() { return [page.seen.samples[0].heard?.voiceId ?? null, page.seen.samples[1]?.heard?.voiceId ?? null, book.paused ? null : 'the book', samples.paused ? null : 'a voice']; },
  };
};

test('a sample in the settings ends the one of the list behind them, and after it the book goes on', async (t) => {
  const both = await openBoth(t);
  await both.page.hear(0, 'bella');
  assert.deepEqual(both.now, ['bella', null, null, 'a voice']);
  await both.page.hear(1, 'heart', 'natural');
  assert.deepEqual(both.now, [null, 'heart', null, 'a voice'], 'the book waits through the change');
  await both.ends();
  assert.deepEqual(both.now, [null, null, 'the book', null]);
});

test('the same voice in the other list begins anew, and doesn\'t stop', async (t) => {
  const both = await openBoth(t);
  await both.page.hear(0, 'bella');
  await both.page.hear(1, 'bella');
  assert.deepEqual(both.now, [null, 'bella', null, 'a voice']);
  await both.page.hear(1, 'bella');
  assert.deepEqual(both.now, [null, null, 'the book', null]);
});

test('a list that goes ends only its own sample', async (t) => {
  const both = await openBoth(t);
  await both.page.hear(1, 'bella');
  await both.page.hear(0, 'heart');
  await both.page.change({ samples: 1 });
  assert.deepEqual(both.now, ['heart', null, null, 'a voice']);
  await both.page.change({ samples: 2 });
  await both.page.hear(1, 'bella');
  await both.page.change({ samples: 1 });
  assert.deepEqual(both.now, [null, null, 'the book', null]);
});

test('Play ends the sample of either list, and a sample that fails says so where it was asked for', async (t) => {
  quiet(t);
  const both = await openBoth(t);
  await both.page.hear(1, 'bella');
  await both.page.act(() => { both.page.store.togglePlay(); });
  assert.deepEqual(both.now, [null, null, 'the book', null]);
  both.server.refusals.set('sample heart', { answer: refused('SpeechSynthesisFailed', 2003, 'x', 500), times: 1 });
  await both.page.hear(1, 'heart');
  assert.deepEqual([both.now, both.page.seen.samples.map(({ failedVoiceId }) => failedVoiceId)], [[null, null, 'the book', null], [null, 'heart']]);
});
