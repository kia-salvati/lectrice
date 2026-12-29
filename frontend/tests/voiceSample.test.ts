import { FakeAudio, storage } from './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import { resolveObjectURL } from 'node:buffer';
import assert from 'node:assert/strict';
import { Fragment, createElement, useLayoutEffect } from 'react';
import { openApp, render } from './harness/hooks.ts';
import { json, nothing, refused, serve } from './harness/server.ts';
import type { VoiceSample } from '../src/player/useVoiceSample.ts';
import type { OpenedDocument } from '../src/types/document.ts';
import type { PauseStyle } from '../src/utils/timeLeft.ts';

storage.setItem('lectrice.volume', '40');
const app = await openApp();
after(() => app.close());
const { useVoiceSample } = await app.load<typeof import('../src/player/useVoiceSample.ts')>('/src/player/useVoiceSample.ts');
const { useReadingWaits } = await app.load<typeof import('../src/player/useReadingWaits.ts')>('/src/player/useReadingWaits.ts');
const { HeardBook } = await app.load<typeof import('../src/player/HeardBook.tsx')>('/src/player/HeardBook.tsx');
const { useSpeech } = await app.load<typeof import('../src/player/useSpeech.ts')>('/src/player/useSpeech.ts');
const store = await app.load<typeof import('../src/player/playerStore.ts')>('/src/player/playerStore.ts');

const bookOf = (id: string): OpenedDocument => ({
  id, title: `The ${id}`, sourceFileName: `${id}.pdf`, pageCount: 1, cleanerVersion: 1, pages: [], toc: [], lastSentenceId: 0, listenedAt: null,
  blocks: [{ id: 0, kind: 'paragraph', pageIndex: 1, sentences: Array.from({ length: 40 }, (_, at) => ({ id: at, text: `Sentence ${at} of the ${id}.`, pageIndex: 1 })) }],
});

const server = {
  /** "bella", "cancel bella" */
  told: [] as string[],
  /** Voices whose sample takes until this is over. */
  slow: new Map<string, Promise<void>>(),
  broken: new Set<string>(),
  requests: new Map<string, string>(),
};
beforeEach(() => {
  Object.assign(server, { told: [] });
  server.slow.clear();
  server.broken.clear();
  serve(async ({ method, url, init }) => {
    const { pathname } = url;
    if (pathname === '/api/health') return json({ status: 'ok', speechEngine: 'ready' });
    if (pathname === '/api/voices') return json({ defaultVoiceId: 'heart', voices: ['heart', 'bella', 'adam'].map((id) => ({ id, name: id, language: 'en-US', gender: 'female' })) });
    const cancelled = /^\/api\/requests\/(\w+)$/.exec(pathname)?.[1];
    if (cancelled) {
      if (server.requests.has(cancelled)) server.told.push(`${method === 'DELETE' ? 'cancel' : method} ${server.requests.get(cancelled)}`);
      return nothing;
    }
    const voice = /^\/api\/voices\/(\w+)\/sample$/.exec(pathname)?.[1];
    if (voice === undefined) return method === 'GET' ? { status: 200, body: 'book' } : nothing;
    server.requests.set(new Headers(init.headers).get('X-Request-Id') ?? '', voice);
    server.told.push([voice, url.searchParams.get('pauses')].filter(Boolean).join(' '));
    await server.slow.get(voice);
    return server.broken.has(voice) ? refused('SpeechSynthesisFailed', 2003, 'Speech generation failed.', 500) : { status: 200, body: voice };
  });
});

/** Both live as long as the page, so all tests share them. The player makes its own when the first book is heard, the list when it is there. */
let book: FakeAudio | null = null;
let sampleAudio: FakeAudio | null = null;

/** A page with the player, which reads, and the list of voices while `hasList`. */
const openPage = async (t: TestContext) => {
  t.mock.method(console, 'error', () => {});
  let sample: VoiceSample | null = null;
  const List = () => {
    const now = useVoiceSample();
    useLayoutEffect(() => { sample = now; });
    return null;
  };
  interface Screen { hasList: boolean; isWriting: boolean; }
  const App = ({ hasList, isWriting }: Screen) => {
    useReadingWaits(isWriting);
    return createElement(Fragment, null, createElement(HeardBook, { speech: useSpeech('fast') }), hasList && createElement(List));
  };
  let screen: Screen = { hasList: false, isWriting: false };
  const drawn = await render(App, screen);
  t.after(async () => {
    await drawn.after(() => { void store.stopHearing('kite'); });
    await drawn.after(() => { void store.stopHearing('lamp'); });
    await drawn.unmount();
  });
  const change = (next: Partial<Screen>) => drawn.rerender((screen = { ...screen, ...next }));
  await drawn.after(() => { store.listenTo(bookOf('kite')); });
  book ??= FakeAudio.current;
  await change({ hasList: true });
  sampleAudio ??= FakeAudio.current;
  return {
    book,
    audio: sampleAudio,
    get now() { return sample!; },
    act: drawn.after,
    change,
    hear: (voiceId: string, pauses: PauseStyle) => drawn.after(() => sample!.hear(voiceId, pauses)),
    press: (voiceId: string) => drawn.after(() => sample!.toggle(voiceId)),
  };
};
type Page = Awaited<ReturnType<typeof openPage>>;

/** "Only the book", "only bella": who is heard, and never two. */
const speaks = async ({ book: { paused }, audio }: Page): Promise<string> => {
  const voices = [paused ? [] : ['the book'], audio.paused || audio.src === null ? [] : [await resolveObjectURL(audio.src)?.text() ?? 'let go of']].flat();
  return voices.join(' and ') || 'nobody';
};
const later = () => {
  let resolve = () => {};
  const promise = new Promise<void>((done) => { resolve = done; });
  return { promise, resolve };
};

test('a sample: the book waits while it is made and heard, and goes on after it in the middle of its sentence', async (t) => {
  const page = await openPage(t);
  assert.equal(await speaks(page), 'the book');
  page.book.currentTime = 4;
  const made = later();
  server.slow.set('bella', made.promise);
  await page.press('bella');
  assert.deepEqual([page.now.heard, await speaks(page)], [{ voiceId: 'bella', isPlaying: false }, 'nobody']);
  await page.act(made.resolve);
  assert.deepEqual([page.now.heard, await speaks(page), page.audio.volume], [{ voiceId: 'bella', isPlaying: true }, 'bella', 0.4]);
  const { loads } = page.book;
  await page.act(() => { page.audio.dispatchEvent(new Event('ended')); });
  assert.deepEqual([page.now.heard, await speaks(page), Math.round(page.book.currentTime), page.book.loads], [null, 'the book', 4, loads]);
  assert.deepEqual([page.audio.src, page.audio.touchedWhileOpening], [null, 0]);
});

test('every way a sample can end hands the voice back to the book', async (t) => {
  const never = later().promise;
  const ways: Record<string, (page: Page) => Promise<void>> = {
    'pressed again': (page) => page.press('bella'),
    'the clip cannot be played': (page) => page.act(() => {
      page.audio.isOpening = false;
      page.audio.dispatchEvent(new Event('error'));
    }),
    'the list is closed or its page left': (page) => page.change({ hasList: false }),
    'another one fails': async (page) => {
      server.broken.add('adam');
      await page.press('adam');
      assert.equal(page.now.failedVoiceId, 'adam');
    },
    'another one, stopped while it is made': async (page) => {
      server.slow.set('adam', never);
      await page.press('adam');
      assert.equal(await speaks(page), 'nobody');
      await page.press('adam');
      assert.deepEqual(server.told, ['bella', 'adam', 'cancel adam']);
    },
    'another one, left while it is made': async (page) => {
      server.slow.set('adam', never);
      await page.press('adam');
      await page.change({ hasList: false });
      assert.deepEqual(server.told, ['bella', 'adam', 'cancel adam']);
    },
  };
  const page = await openPage(t);
  for (const [name, way] of Object.entries(ways)) {
    Object.assign(server, { told: [] });
    await page.change({ hasList: true });
    await page.press('bella');
    assert.equal(await speaks(page), 'bella', name);
    await way(page);
    assert.equal(await speaks(page), 'the book', name);
  }
  assert.equal(page.audio.touchedWhileOpening, 0);
});

test('one after the other: only the last one pressed is heard, and the book waits through all of them', async (t) => {
  const page = await openPage(t);
  const plays = t.mock.method(page.book, 'play');
  const made = later();
  server.slow.set('bella', made.promise);
  for (const voice of ['heart', 'bella', 'adam']) await page.press(voice);
  await page.act(made.resolve);
  assert.deepEqual([page.now.heard, await speaks(page), server.told], [{ voiceId: 'adam', isPlaying: true }, 'adam', ['heart', 'bella', 'adam', 'cancel bella']]);
  assert.equal(plays.mock.callCount(), 0);
  // The end of one and the press on the next in the same moment.
  await page.act(() => {
    page.audio.dispatchEvent(new Event('ended'));
    page.now.toggle('heart');
  });
  assert.equal(await speaks(page), 'heart');
  await page.act(() => { page.audio.dispatchEvent(new Event('ended')); });
  assert.equal(await speaks(page), 'the book');
});

test('a clip that is being opened is left alone, and what it still tells does not end the next sample', async (t) => {
  const page = await openPage(t);
  t.after(() => { page.audio.opensByHand = false; });
  page.audio.opensByHand = true;
  await page.press('bella');
  await page.press('adam');
  await page.act(() => {
    page.audio.isOpening = false;
    page.audio.dispatchEvent(new Event('error'));
  });
  assert.deepEqual([page.now.failedVoiceId, page.now.heard?.voiceId, page.audio.touchedWhileOpening], [null, 'adam', 0]);
  await page.act(() => page.audio.open());
  assert.equal(await speaks(page), 'adam');
  await page.press('bella');
  await page.change({ hasList: false });
  await page.act(() => page.audio.open());
  assert.deepEqual([await speaks(page), page.audio.src, page.audio.touchedWhileOpening], ['the book', null, 0]);
});

test('"Hear it" says which pauses, begins anew with others while it is heard, and the book waits through all of it', async (t) => {
  const page = await openPage(t);
  const plays = t.mock.method(page.book, 'play');
  await page.hear('bella', 'natural');
  await page.hear('bella', 'long');
  assert.deepEqual([server.told, page.now.heard, await speaks(page), plays.mock.callCount()], [['bella natural', 'bella long'], { voiceId: 'bella', isPlaying: true }, 'bella', 0]);
  const made = later();
  server.slow.set('bella', made.promise);
  await page.hear('bella', 'short');
  await page.hear('bella', 'natural');
  assert.deepEqual(server.told.slice(2), ['bella short', 'cancel bella', 'bella natural'].sort((a, b) => Number(a.startsWith('cancel')) - Number(b.startsWith('cancel'))));
  await page.press('bella');
  assert.equal(await speaks(page), 'the book');
});

test('Play, and another book, end the sample; a book that was paused stays paused after one', async (t) => {
  const page = await openPage(t);
  await page.press('bella');
  await page.act(() => { store.togglePlay(); });
  assert.deepEqual([page.now.heard, await speaks(page)], [null, 'the book']);
  await page.press('bella');
  await page.act(() => { store.listenTo(bookOf('lamp')); });
  assert.deepEqual([page.now.heard, await speaks(page)], [null, 'the book']);
  await page.act(() => { store.togglePlay(); });
  await page.press('bella');
  assert.equal(await speaks(page), 'bella');
  await page.act(() => { page.audio.dispatchEvent(new Event('ended')); });
  assert.equal(await speaks(page), 'nobody');
});

test('a sample that ends while a note is written does not bring the book back', async (t) => {
  const page = await openPage(t);
  await page.change({ isWriting: true });
  await page.press('bella');
  await page.act(() => { page.audio.dispatchEvent(new Event('ended')); });
  assert.equal(await speaks(page), 'nobody');
  await page.change({ isWriting: false });
  assert.equal(await speaks(page), 'the book');
});

test('no clip stood in the element of the samples before its first play()', () => {
  assert.ok(sampleAudio !== null && sampleAudio.waits.length > 10 && Math.max(...sampleAudio.waits) < 50);
});
