import { FakeAudio, FakeElement, mediaSession, openDialogs, pressKey, pressMediaKey, sessionValues, storage } from './harness/browser.ts';
import { readFileSync } from 'node:fs';
import { resolveObjectURL } from 'node:buffer';
import { beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { Fragment, createElement, useLayoutEffect } from 'react';
import { openApp, render } from './harness/hooks.ts';
import { json, nothing, refused, serve } from './harness/server.ts';
import type { Playback } from '../src/hooks/usePlayback.ts';
import { leftBehind, staysHeard } from '../src/player/heardBookRules.ts';
import type { Heard, HeardState } from '../src/player/heardBookRules.ts';
import type { SampleState } from '../src/desktop/components/SampleCard/SampleCard.tsx';
import type { Speech } from '../src/player/useSpeech.ts';
import type { WaitingBook } from '../src/player/playerStore.ts';
import type { SmallPlayer } from '../src/utils/smallPlayer.ts';
import type { OpenedDocument } from '../src/types/document.ts';

interface HeardCase {
  name: string;
  heard: { book: string; is: HeardState; played: boolean } | null;
  does: { open: string } | { listen: string };
  after: { heard: string; starts: boolean | null };
  waits: { book: string; goBackPlays: boolean } | null;
}
const CASES = (JSON.parse(readFileSync(new URL('../../shared-cases/heard-book.json', import.meta.url), 'utf8')) as { cases: HeardCase[] }).cases;

for (const { name, heard, does, after: expected, waits } of CASES) {
  test(`which book is heard: ${name}`, () => {
    const before: Heard | null = heard && { documentId: heard.book, state: heard.is, wasPlayed: heard.played };
    if ('open' in does) {
      const stays = staysHeard(before, does.open);
      assert.deepEqual([stays ? before?.documentId : does.open, stays ? null : false], [expected.heard, expected.starts]);
      assert.equal(waits, null);
    } else {
      assert.deepEqual([does.listen, true], [expected.heard, expected.starts]);
      assert.deepEqual(leftBehind(before), waits && { documentId: waits.book, playsAgain: waits.goBackPlays });
    }
  });
}

const SENTENCES = 60;
/** Each book was left somewhere else. */
const PLACES: Record<string, number> = { kite: 10, lamp: 20, boat: 30 };
const BOOKS = Object.keys(PLACES);

const bookOf = (id: string, words = 'Sentence'): OpenedDocument => ({
  id,
  title: `The ${id}`,
  sourceFileName: `${id}.pdf`,
  pageCount: 1,
  cleanerVersion: 1,
  pages: [],
  toc: [],
  blocks: [{ id: 0, kind: 'paragraph', pageIndex: 1, sentences: Array.from({ length: SENTENCES }, (_, at) => ({ id: at, text: `${words} ${at} of the ${id}.`, pageIndex: 1 })) }],
  lastSentenceId: PLACES[id],
  listenedAt: null,
});

const voice = (id: string) => ({ id, name: id, language: 'en-US', gender: 'female' });

/** The server's side. */
const server = {
  /** Requests in order: "open kite", "audio kite 10 heart", "saved kite 11 heard", "stop kite". */
  told: [] as string[],
  voices: ['heart'],
  engine: 'ready',
  missing: new Set<string>(),
  /** Sentences whose audio is refused: "kite 11". */
  refusals: new Map<string, ReturnType<typeof refused>>(),
  names: new Map<string, string>(),
  texts: new Map<string, OpenedDocument>(),
  /** Books whose text takes until this is over. */
  slow: new Map<string, Promise<void>>(),
  /** The list of voices is refused so many times. */
  voicesRefused: 0,
  /** While a voice model is changed every request but a cancel waits. */
  switching: null as Promise<void> | null,
};
const told = (what: string) => server.told.filter((line) => line.startsWith(what));

const answer = async (method: string, url: URL, body: string) => {
  if (url.pathname.startsWith('/api/requests/')) return nothing;
  await server.switching;
  if (url.pathname === '/api/health') return json({ status: 'ok', speechEngine: server.engine });
  if (server.engine === 'failed' && (url.pathname === '/api/voices' || url.pathname.endsWith('/audio'))) return refused('SpeechEngineUnavailable', 2002, 'No voice.', 503);
  if (url.pathname === '/api/voices' && server.voicesRefused > 0) {
    server.voicesRefused -= 1;
    return refused('StorageFailed', 9001, 'The disk does not answer.', 500);
  }
  if (url.pathname === '/api/voices') return json({ voices: server.voices.map(voice), defaultVoiceId: server.voices[0] });
  const [, id, rest = ''] = /^\/api\/documents\/(\w+)\/?(.*)$/.exec(url.pathname) ?? [];
  assert.ok(id, url.pathname);
  if (server.missing.has(id)) return refused('DocumentNotFound', 1101, 'Document not found.', 404);
  const title = server.names.get(id) ?? `The ${id}`;
  if (rest === '') {
    server.told.push(`open ${id}`);
    await server.slow.get(id);
    return json({ ...(server.texts.get(id) ?? bookOf(id)), title });
  }
  if (rest === 'summary') return json({ id, title, isOutdated: false });
  if (rest === 'position') {
    const { sentenceId, listened } = JSON.parse(body) as { sentenceId: number; listened: boolean };
    server.told.push(`saved ${id} ${sentenceId}${listened ? ' heard' : ''}`);
    return nothing;
  }
  if (rest === 'read-ahead') {
    assert.equal(method, 'DELETE');
    server.told.push(`stop ${id}`);
    return nothing;
  }
  const sentenceId = /^sentences\/(\d+)\/audio$/.exec(rest)?.[1];
  assert.ok(sentenceId, rest);
  const spoken = `${id} ${sentenceId} ${url.searchParams.get('voice')}`;
  server.told.push(`audio ${spoken}`);
  if (!server.voices.includes(url.searchParams.get('voice') ?? '')) return refused('VoiceUnknown', 2001, 'Unknown voice.', 422);
  const refusal = server.refusals.get(`${id} ${sentenceId}`);
  if (refusal) return refusal;
  return { status: 200, body: spoken };
};

beforeEach(() => {
  storage.clear();
  sessionValues.removeItem('lectrice.heardBook');
  sessionValues.removeItem('lectrice.goingsOn');
  window.location.hash = '';
  openDialogs.length = 0;
  Object.assign(server, { told: [], voices: ['heart'], engine: 'ready', voicesRefused: 0, switching: null });
  server.missing.clear();
  server.slow.clear();
  server.refusals.clear();
  server.names.clear();
  server.texts.clear();
  serve(({ method, url, init }) => answer(method, url, String(init.body)));
});

/** The app's modules with their state, and its screens without anything to see. Another one is the page after a reload. */
const loadPage = async () => {
  const app = await openApp();
  const { HeardBook } = await app.load<typeof import('../src/player/HeardBook.tsx')>('/src/player/HeardBook.tsx');
  const { useSpeech } = await app.load<typeof import('../src/player/useSpeech.ts')>('/src/player/useSpeech.ts');
  const { useReadingWaits } = await app.load<typeof import('../src/player/useReadingWaits.ts')>('/src/player/useReadingWaits.ts');
  const { useBookOnScreen } = await app.load<typeof import('../src/player/useBookOnScreen.ts')>('/src/player/useBookOnScreen.ts');
  const { bringBackHeardBook, readBookAgain } = await app.load<typeof import('../src/player/bringBackHeardBook.ts')>('/src/player/bringBackHeardBook.ts');
  const store = await app.load<typeof import('../src/player/playerStore.ts')>('/src/player/playerStore.ts');
  const { useOneVoice } = await app.load<typeof import('../src/player/useOneVoice.ts')>('/src/player/useOneVoice.ts');
  const { useSmallPlayer } = await app.load<typeof import('../src/player/useSmallPlayer.ts')>('/src/player/useSmallPlayer.ts');
  const settings = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');

  interface Screen { book: string | null; engineVersion: string; loadAgain: (() => Promise<void>) | null; namesVersion: number; isWriting: boolean; sample: SampleState; }
  const seen = { heard: null as string | null, playback: null as Playback | null, isListening: false, isKiteRead: false, wasPlayed: false, message: null as string | null, waiting: null as WaitingBook | null, small: null as SmallPlayer | null, speech: null as Speech | null, book: null as OpenedDocument | null, ownPlayback: null as Playback | null, libraryDraws: 0 };

  const BookPage = ({ id, isWriting }: { id: string; isWriting: boolean }) => {
    const { book } = useBookOnScreen(id);
    const ownPlayback = store.usePlaybackOf(id);
    useReadingWaits(isWriting);
    useLayoutEffect(() => {
      Object.assign(seen, { book, ownPlayback });
      return () => { Object.assign(seen, { book: null, ownPlayback: null }); };
    });
    return null;
  };
  const Library = () => {
    useLayoutEffect(() => { seen.libraryDraws += 1; });
    return null;
  };
  const Pill = () => {
    const heard = store.usePlayer((player) => player.heard?.document.id ?? null);
    const playback = store.usePlayer((player) => player.playback);
    const wasPlayed = store.usePlayer((player) => player.wasPlayed);
    const isListening = store.useIsListening();
    const isKiteRead = store.useIsBookBeingRead('kite');
    const message = store.usePlayer((player) => player.message?.kind ?? null);
    const waiting = store.usePlayer((player) => player.waiting);
    const small = useSmallPlayer({ isLibrary: true });
    useLayoutEffect(() => { Object.assign(seen, { heard, playback, wasPlayed, isListening, isKiteRead, message, waiting, small }); });
    return null;
  };
  let samplesStopped = 0;
  const stopSample = () => { samplesStopped += 1; };
  const App = ({ book, engineVersion, loadAgain, namesVersion, isWriting, sample }: Screen) => {
    const speech = useSpeech(engineVersion, loadAgain);
    useLayoutEffect(() => { seen.speech = speech; });
    useOneVoice(sample === 'loading' || sample === 'playing', stopSample);
    const page = book === null ? createElement(Library) : createElement(BookPage, { key: book, id: book, isWriting });
    return createElement(Fragment, null, createElement(HeardBook, { speech, namesVersion }), page, createElement(Pill));
  };

  const start = async () => {
    bringBackHeardBook({ isInShell: true });
    let screen: Screen = { book: /^#\/read\/(\w+)$/.exec(window.location.hash)?.[1] ?? null, engineVersion: 'fast', loadAgain: null, namesVersion: 0, isWriting: false, sample: 'idle' };
    const drawn = await render(App, screen);
    const change = (next: Partial<Screen>) => {
      screen = { ...screen, ...next };
      if ('book' in next) window.dispatchEvent(new Event('hashchange'));
      return drawn.rerender(screen);
    };
    return {
      seen,
      store,
      settings,
      readBookAgain,
      samplesStopped: () => samplesStopped,
      audio: FakeAudio.current,
      get audioNow() { return FakeAudio.current; },
      get screen() { return screen; },
      act: drawn.after,
      change,
      open: (book: string) => change({ book }),
      library: () => change({ book: null }),
      togglePlay: () => drawn.after(() => { store.togglePlay(); }),
      sentenceEnds: () => drawn.after(() => { FakeAudio.current.dispatchEvent(new Event('ended')); }),
      leave: async () => {
        await drawn.unmount();
        await app.close();
      },
    };
  };
  return start();
};

const openPage = async (t: TestContext) => {
  const page = await loadPage();
  t.after(() => page.leave());
  return page;
};
type Page = Awaited<ReturnType<typeof loadPage>>;

/** The clip in the element, as the server sent it; null when it is empty. */
const clipIn = async ({ audioNow: { src } }: Page): Promise<string | null> => (src === null ? null : await resolveObjectURL(src)?.text() ?? 'let go of');
const now = ({ seen }: Page) => [seen.heard, seen.playback?.status, seen.playback?.currentSentenceId];

const quiet = (t: TestContext) => {
  t.mock.method(console, 'error', () => {});
  t.mock.method(console, 'warn', () => {});
};

test('the voice goes on in the library, sentence after sentence, and the library is not drawn again for it', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  assert.deepEqual(now(page), ['kite', 'paused', 10]);
  await page.togglePlay();
  await page.library();
  const draws = page.seen.libraryDraws;
  assert.deepEqual([now(page), page.audioNow.paused, page.audioNow.loads], [['kite', 'playing', 10], false, 1]);
  await page.sentenceEnds();
  await page.sentenceEnds();
  assert.deepEqual([now(page), page.audioNow.paused, await clipIn(page)], [['kite', 'playing', 12], false, 'kite 12 heart']);
  assert.equal(page.seen.libraryDraws, draws);
  assert.deepEqual([told('stop'), told('saved')[0]], [[], 'saved kite 11 heard']);
  await page.act(() => pressMediaKey('pause'));
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'paused', 12], true], 'the media keys work there, too');
});

test('back on its page the heard book is there at once: no text is loaded again and no sound stops', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  await page.sentenceEnds();
  await page.open('kite');
  assert.deepEqual([page.seen.book?.id, page.seen.ownPlayback?.currentSentenceId, page.audioNow.paused], ['kite', 11, false]);
  assert.deepEqual([told('open'), page.audioNow.loads], [['open kite'], 2]);
});

test('a look at another book: it stands at its own place, saves nothing, and the voice goes on', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  await page.open('lamp');
  assert.deepEqual([page.seen.book?.lastSentenceId, page.seen.ownPlayback, now(page)], [20, null, ['kite', 'playing', 10]]);
  assert.deepEqual([...page.store.booksAtHand()], ['kite', 'lamp'], 'the heard one first: a restored backup leaves both where they are');
  await page.sentenceEnds();
  assert.deepEqual(now(page), ['kite', 'playing', 11]);
  await page.togglePlay();
  assert.deepEqual([now(page), page.seen.ownPlayback], [['kite', 'paused', 11], null], 'Space there is for the heard book');
  await page.library();
  assert.deepEqual([told('saved lamp'), told('audio lamp'), told('stop')], [[], [], []]);
});

/** What happens in that moment, and how many clips are put into the element for it. */
const COMES_AT_PLAY: Record<string, { comes: (page: Page) => Promise<void>; clips: number }> = {
  'another book is opened': { comes: (page) => page.open('lamp'), clips: 1 },
  'its text was made again': {
    comes: (page) => page.act(() => {
      server.texts.set('kite', bookOf('kite', 'Line'));
      page.readBookAgain('kite');
    }),
    clips: 2,
  },
  '"Listen to" the same book': { comes: (page) => page.act(() => { page.store.listenTo(bookOf('kite')); }), clips: 1 },
  'a sentence of it is pressed': { comes: (page) => page.act(() => { page.store.listenTo(bookOf('kite'), 10); }), clips: 1 },
};
for (const [what, { comes, clips }] of Object.entries(COMES_AT_PLAY)) {
  test(`Play was pressed and its clip is still being opened: the book is listened to already when ${what}`, async (t) => {
    const page = await openPage(t);
    await page.open('kite');
    page.audioNow.opensByHand = true;
    await page.togglePlay();
    assert.deepEqual([page.audioNow.isOpening, now(page)], [true, ['kite', 'paused', 10]], 'nothing is drawn anew at Play');
    await comes(page);
    for (let clip = 0; clip < clips; clip += 1) await page.act(() => page.audioNow.open());
    assert.deepEqual([now(page), page.audioNow.paused, page.audioNow.loads, page.audioNow.touchedWhileOpening], [['kite', 'playing', 10], false, clips, 0]);
  });
}

test('a paused book gives way to the one that is opened: its place is saved and its read-ahead ends', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.togglePlay();
  await page.library();
  assert.deepEqual([now(page), told('stop')], [['kite', 'paused', 10], []], 'in the library it stays in the player');
  await page.open('lamp');
  assert.deepEqual([now(page), page.seen.ownPlayback?.currentSentenceId, page.audioNow.src], [['lamp', 'paused', 20], 20, null]);
  assert.deepEqual([told('stop'), told('saved')], [['stop kite'], ['saved kite 10 heard']]);
});

test('a removal would end the voice only of the book that is read, also while the reading waits for a note', async (t) => {
  const page = await openPage(t);
  const isRead = () => page.seen.isKiteRead;
  await page.open('kite');
  assert.equal(isRead(), false, 'opened, and never played');
  await page.togglePlay();
  assert.equal(isRead(), true);
  await page.library();
  assert.equal(isRead(), true, 'in the library, where the question is');
  await page.open('lamp');
  await page.change({ isWriting: true });
  assert.deepEqual([page.seen.playback?.status, isRead()], ['paused', true], 'it goes on by itself');
  await page.change({ isWriting: false });
  assert.equal(isRead(), true);
  await page.togglePlay();
  assert.equal(isRead(), false, 'paused');
  await page.act(() => { page.store.listenTo(page.seen.book!); });
  assert.deepEqual([now(page)[0], isRead()], ['lamp', false], 'the voice is another book’s');
});

test('another book takes over: it plays from the pressed sentence, and the one before keeps its place', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.sentenceEnds();
  await page.open('lamp');
  const shown = page.seen.book!;
  let left: unknown;
  await page.act(() => { left = page.store.listenTo(shown, 25); });
  assert.deepEqual(left, { documentId: 'kite', playsAgain: true });
  assert.deepEqual([now(page), await clipIn(page), page.audioNow.paused], [['lamp', 'playing', 25], 'lamp 25 heart', false]);
  assert.deepEqual([page.seen.ownPlayback?.currentSentenceId, page.seen.book?.id], [25, 'lamp']);
  assert.deepEqual([told('stop'), told('saved kite').at(-1), told('saved lamp').at(-1)], [['stop kite'], 'saved kite 11 heard', 'saved lamp 25']);
  assert.equal(page.audioNow.touchedWhileOpening, 0);

  // Back to it while the page still shows the other one.
  await page.act(() => { page.store.listenTo({ ...bookOf('kite'), lastSentenceId: 11 }); });
  assert.deepEqual([now(page), page.seen.ownPlayback, page.seen.book?.lastSentenceId], [['kite', 'playing', 11], null, 25], 'the page stays where the voice was last');
});

test('"Listen to" the book that is heard already goes on with it: no clip is lost and nothing "waits"', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  await page.sentenceEnds();
  const { loads } = page.audioNow;
  await page.act(() => { assert.equal(page.store.listenTo(bookOf('kite')), null); });
  assert.deepEqual([now(page), page.audioNow.loads, page.seen.waiting], [['kite', 'playing', 11], loads, null]);
  await page.act(() => { page.store.listenTo(bookOf('kite'), 17); });
  assert.deepEqual([now(page), await clipIn(page)], [['kite', 'playing', 17], 'kite 17 heart']);
  await page.togglePlay();
  await page.act(() => { page.store.listenTo(bookOf('kite')); });
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 17], false]);
  await page.act(() => { page.store.listenTo(bookOf('kite'), SENTENCES - 1); });
  await page.sentenceEnds();
  assert.equal(page.seen.playback?.status, 'ended');
  await page.act(() => { page.store.listenTo(bookOf('kite'), 30); });
  assert.deepEqual([now(page), await clipIn(page), page.seen.waiting], [['kite', 'playing', 30], 'kite 30 heart', null], 'a finished book begins where it was asked to, not at its start');
});

test('the book before waits at its place, under its name of now, until it is heard again, removed or forgotten', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.sentenceEnds();
  const listenToLamp = () => page.act(() => { page.store.listenTo(bookOf('lamp')); });
  const waits = () => page.seen.waiting && [page.seen.waiting.document.title, page.seen.waiting.pageLabel, page.seen.waiting.playsAgain];
  await listenToLamp();
  assert.deepEqual(waits(), ['The kite', '1', true]);
  await page.act(() => page.store.renameBook('kite', 'Wind'));
  assert.deepEqual(waits(), ['Wind', '1', true]);
  await page.act(() => page.store.goBackToWaiting());
  assert.deepEqual([now(page), waits()], [['kite', 'playing', 11], null]);

  await page.togglePlay();
  await listenToLamp();
  assert.deepEqual(waits(), ['Wind', '1', false]);
  await page.act(() => page.store.goBackToWaiting());
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'paused', 11], true], 'it was paused, so it is again');

  await listenToLamp();
  await page.act(() => { void page.store.stopHearing('kite'); });
  assert.deepEqual([now(page), waits()], [['lamp', 'playing', 20], null], 'a removed book has nothing to go back to');
  await page.act(() => page.store.goBackToWaiting());
  assert.equal(now(page)[0], 'lamp');
  await page.act(() => { page.store.listenTo(bookOf('boat')); });
  await page.act(() => page.store.dismissWaiting());
  assert.equal(waits(), null);
});

test('"Go back to it": the book before was paused, and its player is there again in the library', async (t) => {
  const page = await openPage(t);
  await page.act(() => { page.store.listenTo(bookOf('kite')); });
  await page.togglePlay();
  assert.deepEqual([now(page), page.seen.small?.state], [['kite', 'paused', 10], 'paused']);
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  assert.equal(page.seen.waiting?.document.id, 'kite');
  await page.act(() => page.store.goBackToWaiting());
  assert.deepEqual([now(page), page.seen.small?.state], [['kite', 'paused', 10], 'paused']);
  await page.togglePlay();
  assert.deepEqual(now(page), ['kite', 'playing', 10]);
});

test('a book that was paused an hour ago begins a few sentences earlier, also when another one was in the player since', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.togglePlay();
  t.mock.timers.enable({ apis: ['Date'], now: Date.now() + 3_600_000 });
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  await page.act(() => page.store.goBackToWaiting());
  await page.togglePlay();
  assert.equal(page.seen.heard, 'kite');
  assert.ok(Number(page.seen.playback?.currentSentenceId) < 10, String(now(page)));
  // It is read now: taking its turn again just after that it goes on where it was.
  const place = page.seen.playback?.currentSentenceId;
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  await page.act(() => page.store.goBackToWaiting());
  assert.deepEqual(now(page), ['kite', 'playing', place]);
});

test('a look at another book while the first one is paused: back at the first, its player is there in the library as before', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.togglePlay();
  await page.open('lamp');
  await page.library();
  assert.equal(page.seen.small, null, 'the lamp was only opened');
  await page.open('kite');
  await page.library();
  assert.equal(page.seen.small?.state, 'paused');
  // Removed and added again, it is a new book.
  await page.act(() => page.store.stopHearing('kite'));
  await page.open('kite');
  await page.library();
  assert.equal(page.seen.small, null);
});

test('a finished book that comes back is finished, with "Start again", also with another text', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.seen.playback?.moveTo({ kind: 'jump', sentenceId: SENTENCES - 1 }));
  await page.sentenceEnds();
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  await page.act(() => page.store.goBackToWaiting());
  await page.library();
  assert.deepEqual([now(page), page.seen.small?.buttons], [['kite', 'ended', SENTENCES - 1], ['startAgain']]);
  server.texts.set('kite', { ...bookOf('kite', 'Word'), lastSentenceId: SENTENCES - 2 });
  await page.act(() => page.readBookAgain('kite'));
  assert.deepEqual(now(page), ['kite', 'ended', SENTENCES - 2]);
  await page.act(() => page.store.startAgain());
  assert.deepEqual(now(page), ['kite', 'playing', 0]);
});

test('a finished book begins again from any screen, and only a finished one', async (t) => {
  const page = await openPage(t);
  server.texts.set('kite', { ...bookOf('kite'), lastSentenceId: SENTENCES - 1 });
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.store.startAgain());
  assert.deepEqual(now(page), ['kite', 'playing', SENTENCES - 1]);
  await page.library();
  await page.sentenceEnds();
  assert.deepEqual(now(page), ['kite', 'ended', SENTENCES - 1]);
  await page.act(() => page.store.startAgain());
  assert.deepEqual([now(page), await clipIn(page), page.audioNow.paused], [['kite', 'playing', 0], 'kite 0 heart', false]);
});

test('what the small player shows, screen by screen', async (t) => {
  const page = await openPage(t);
  const shows = () => page.seen.small && [page.seen.small.state, page.seen.small.words.map(({ text }) => text).join(' · ')];
  await page.open('kite');
  await page.library();
  assert.equal(shows(), null, 'a book that was only opened');
  await page.open('kite');
  await page.togglePlay();
  assert.equal(shows(), null, 'its own page has the pill');
  await page.library();
  assert.deepEqual([shows(), page.seen.small?.leadsTo], [['playing', 'The kite · p. 1'], 'Back to The kite, page 1']);
  await page.act(() => page.store.holdReading());
  assert.deepEqual(shows(), ['waiting', 'Paused · The kite']);
  await page.act(() => page.store.goOnReading());
  await page.open('lamp');
  await page.togglePlay();
  assert.deepEqual(shows(), ['paused', 'Paused · The kite']);
  await page.togglePlay();
  quiet(t);
  server.engine = 'failed';
  await page.change({ engineVersion: 'failed' });
  assert.deepEqual(shows(), ['stopped', 'The voice stopped']);
  await page.act(() => { void page.store.stopHearing('kite'); });
  assert.equal(shows(), null);
});

test('a book played from the library starts as soon as the voices are known', async (t) => {
  let ready = () => {};
  server.switching = new Promise((resolve) => { ready = resolve; });
  const page = await openPage(t);
  await page.act(() => { page.store.listenTo(bookOf('boat')); });
  assert.deepEqual([now(page), page.seen.small?.state], [['boat', 'preparing', 30], 'preparing']);
  await page.act(ready);
  assert.deepEqual([now(page), page.audioNow.paused], [['boat', 'playing', 30], false]);
});

test('the list of voices could not be read once: Play asks for it again, and says so if that fails, too', async (t) => {
  quiet(t);
  server.voicesRefused = 3;
  const page = await openPage(t);
  assert.deepEqual([page.seen.speech?.voices.status, server.voicesRefused], ['failed', 2]);
  await page.act(() => { page.store.listenTo(bookOf('kite')); });
  assert.deepEqual([state(page), server.voicesRefused], [['paused', 'noVoice', 'stopped'], 1], 'the small player says it on every screen');
  await page.togglePlay();
  assert.deepEqual([state(page), server.voicesRefused], [['paused', 'noVoice', 'stopped'], 0]);
  await page.togglePlay();
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 10], false]);
});

/** A shorter wait for a clip is not drawn. */
const PREPARING_SHOWN_AFTER_MS = 250;
const untilPreparingIsShown = async (page: Awaited<ReturnType<typeof openPage>>) => {
  await new Promise((resolve) => { setTimeout(resolve, PREPARING_SHOWN_AFTER_MS + 20); });
  await page.act(() => {});
};

test('another voice model: the sentence and those that are ready are heard, then the new voice', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  let loaded = () => {};
  server.switching = new Promise((resolve) => { loaded = resolve; });
  server.voices = ['emma'];
  await page.change({ engineVersion: 'loading' });
  assert.deepEqual([now(page), page.audioNow.paused, page.audioNow.loads], [['kite', 'playing', 10], false, 1]);
  await page.sentenceEnds();
  await page.sentenceEnds();
  assert.deepEqual([now(page), await clipIn(page)], [['kite', 'playing', 12], 'kite 12 heart']);
  await page.sentenceEnds();
  await untilPreparingIsShown(page);
  assert.deepEqual([now(page), page.seen.isListening], [['kite', 'preparing', 13], true], 'nothing is ready any more, and nobody says that it failed');
  await page.act(loaded);
  await page.change({ engineVersion: 'full' });
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 13], false]);
  await page.sentenceEnds();
  assert.deepEqual([now(page), await clipIn(page)], [['kite', 'playing', 14], 'kite 14 emma']);
  assert.deepEqual([page.seen.playback?.failure, told('open')], [null, ['open kite']], 'the page was not made anew');
});

test('a switch that fails goes on in the voice of before', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  let back = () => {};
  server.switching = new Promise((resolve) => { back = resolve; });
  await page.change({ engineVersion: 'loading' });
  for (let sentence = 0; sentence < 3; sentence += 1) await page.sentenceEnds();
  await untilPreparingIsShown(page);
  assert.deepEqual(now(page), ['kite', 'preparing', 13]);
  await page.act(back);
  await page.change({ engineVersion: 'fast' });
  assert.deepEqual([now(page), await clipIn(page)], [['kite', 'playing', 13], 'kite 13 heart']);
});

test('without an engine the voice stops, and another one later does not begin by itself', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  server.engine = 'failed';
  await page.change({ engineVersion: 'failed' });
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'paused', 10], true]);
  server.engine = 'ready';
  await page.change({ engineVersion: 'fast' });
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'paused', 10], true]);
  await page.togglePlay();
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 10], false]);
});

/** The desktop's shell: the voice can be lost, and loading it again takes as long as the test says. */
const loseVoice = async (page: Page, book: string | null = null) => {
  const shell = { tries: 0, answer: async (_isLoaded: boolean) => {} };
  const loadAgain = () => {
    shell.tries += 1;
    return new Promise<void>((resolve) => {
      shell.answer = async (isLoaded) => {
        if (isLoaded) server.engine = 'ready';
        await page.act(resolve);
      };
    });
  };
  server.engine = 'failed';
  await page.change({ book, engineVersion: 'failed:fast', loadAgain });
  return shell;
};
const state = ({ seen }: Page) => [seen.playback?.status, seen.playback?.failure?.reason ?? null, seen.small?.state];

test('a lost voice: nothing is tried by itself, and Play loads it once and then reads on', async (t) => {
  quiet(t);
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  const shell = await loseVoice(page);
  assert.deepEqual([state(page), shell.tries], [['paused', 'noVoice', 'stopped'], 0]);
  await page.togglePlay();
  assert.deepEqual([state(page), shell.tries, page.seen.isListening], [['preparing', null, 'preparing'], 1, true]);
  await page.togglePlay();
  await page.togglePlay();
  assert.deepEqual([state(page), shell.tries], [['preparing', null, 'preparing'], 1], 'pause and Play again: one try');
  await shell.answer(true);
  await page.change({ engineVersion: 'ready:fast' });
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 10], false]);
});

test('another try that fails says so again, and one that nobody waits for any more starts nothing', async (t) => {
  quiet(t);
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  const shell = await loseVoice(page);
  await page.act(() => { page.store.goOnWithVoice(); });
  assert.deepEqual(state(page), ['preparing', null, 'preparing'], 'from the window: the book had been read');
  await shell.answer(false);
  assert.deepEqual([state(page), shell.tries], [['paused', 'noVoice', 'stopped'], 1]);
  await page.togglePlay();
  await page.togglePlay();
  await shell.answer(true);
  assert.deepEqual([state(page), shell.tries, page.audioNow.paused], [['paused', null, 'paused'], 2, true]);
});

test('a voice that was lost while the book stood still is loaded for Play, and for "Try again" without a sound', async (t) => {
  quiet(t);
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.togglePlay();
  const shell = await loseVoice(page);
  assert.deepEqual([state(page), page.store.goOnWithVoice()], [['paused', null, 'paused'], false], 'it had not been read');
  await page.act(() => page.seen.speech?.engine.bring?.());
  await shell.answer(true);
  assert.deepEqual([state(page), shell.tries, page.seen.speech?.engine.state], [['paused', null, 'paused'], 1, 'ready']);
  await loseVoice(page).then(async (again) => {
    await page.togglePlay();
    await again.answer(true);
  });
  assert.deepEqual(now(page), ['kite', 'playing', 10]);
});

test('a voice that is lost while a note is written is not loaded by the end of the note', async (t) => {
  quiet(t);
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.change({ isWriting: true });
  const shell = await loseVoice(page, 'kite');
  assert.equal(page.seen.playback?.failure, null, 'it waits for the note, nothing was asked for');
  await page.change({ isWriting: false });
  assert.deepEqual([page.seen.playback?.status, page.seen.playback?.failure?.reason, shell.tries], ['paused', 'noVoice', 0]);
});

test('started without a voice: once it is loaded the voices are read, too, and then the book plays', async (t) => {
  quiet(t);
  server.engine = 'failed';
  const page = await openPage(t);
  const shell = await loseVoice(page);
  await page.open('kite');
  assert.equal(page.seen.speech?.voices.status, 'failed');
  await page.act(() => { page.seen.playback?.play(); });
  await shell.answer(true);
  await page.change({ engineVersion: 'ready:fast' });
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 10], false]);
});

test('a text that was made again shows also in a book that is only on the screen; the voice does not notice', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.open('lamp');
  server.texts.set('lamp', { ...bookOf('lamp', 'Line'), lastSentenceId: 24 });
  await page.act(() => page.readBookAgain('lamp'));
  const block = page.seen.book?.blocks[0];
  assert.deepEqual([block && 'sentences' in block && block.sentences[24].text, page.seen.book?.lastSentenceId], ['Line 24 of the lamp.', 24]);
  assert.deepEqual([now(page), page.audioNow.paused, page.audioNow.loads], [['kite', 'playing', 10], false, 1]);
});

test('the media display names a book without a title by its file, with its chapter', async (t) => {
  server.names.set('kite', '');
  server.texts.set('kite', withChapters('kite', [0, 11]));
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  const shown = () => [mediaSession.metadata?.title, mediaSession.metadata?.artist, mediaSession.metadata?.album];
  assert.deepEqual(shown(), ['kite.pdf', '1. Part 1', 'Lectrice']);
  await page.library();
  await page.sentenceEnds();
  assert.deepEqual(shown(), ['kite.pdf', '2. Part 2', 'Lectrice']);
});

test('an export that finds no voice has the engine asked again, and the voice that works goes on', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.seen.speech!.engine.checkAgain());
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 10], false]);
  server.engine = 'failed';
  await page.act(() => page.seen.speech!.engine.checkAgain());
  assert.deepEqual([now(page), page.seen.playback?.failure?.reason], [['kite', 'paused', 10], 'noVoice']);
});

test('one voice at a time: a sample makes the book wait, however it ends, and the book ends a sample', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  await page.change({ sample: 'loading' });
  assert.deepEqual([now(page), page.audioNow.paused, page.samplesStopped()], [['kite', 'paused', 10], true, 0]);
  await page.change({ sample: 'playing' });
  assert.equal(page.audioNow.paused, true);
  await page.change({ sample: 'idle' });
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 10], false], 'over, stopped or failed');

  await page.change({ sample: 'playing' });
  await page.togglePlay();
  assert.deepEqual([now(page), page.samplesStopped()], [['kite', 'playing', 10], 1]);
  await page.change({ sample: 'idle' });
  assert.deepEqual(now(page), ['kite', 'playing', 10]);
  await page.change({ sample: 'playing' });
  await page.act(() => { page.store.listenTo(bookOf('lamp')); });
  assert.deepEqual([now(page), page.samplesStopped()], [['lamp', 'playing', 20], 2], 'another book, too');
});

const GONE = refused('SentenceNotFound', 1102, 'Sentence not found.', 404);

test('a sentence that is not in the book any more: the book is read again, and the reading goes on at the moved place', async (t) => {
  quiet(t);
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  server.texts.set('kite', { ...bookOf('kite', 'Line'), lastSentenceId: 24 });
  server.refusals.set('kite 13', GONE);
  for (let sentence = 0; sentence < 3; sentence += 1) await page.sentenceEnds();
  assert.deepEqual([now(page), await clipIn(page), page.seen.message, told('open')], [['kite', 'playing', 24], 'kite 24 heart', null, ['open kite', 'open kite']]);
});

test('a sentence that is still not there after that is left out, with the message, and never asked for without end', async (t) => {
  quiet(t);
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  server.refusals.set('kite 13', GONE);
  for (let sentence = 0; sentence < 3; sentence += 1) await page.sentenceEnds();
  assert.deepEqual([now(page), await clipIn(page), page.seen.message, told('open').length], [['kite', 'playing', 14], 'kite 14 heart', 'sentenceLeftOut', 2]);
});

test('a book that is gone altogether stops the voice and says why', async (t) => {
  quiet(t);
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  server.missing.add('kite');
  for (let sentence = 0; sentence < 3; sentence += 1) await page.sentenceEnds();
  assert.deepEqual([now(page), page.seen.playback?.failure], [['kite', 'paused', 13], { reason: 'noBook', detail: 'Document not found.' }]);
});

test('a voice the model does not have: the default one goes on, and the choice is kept for a model that has it', async (t) => {
  quiet(t);
  server.voices = ['heart', 'emma'];
  const page = await openPage(t);
  await page.act(() => page.settings.voiceSetting.set('emma'));
  await page.open('kite');
  await page.togglePlay();
  assert.equal(await clipIn(page), 'kite 10 emma');
  server.voices = ['heart'];
  for (let sentence = 0; sentence < 3; sentence += 1) await page.sentenceEnds();
  assert.deepEqual([now(page), await clipIn(page), page.seen.playback?.failure, page.seen.message], [['kite', 'playing', 13], 'kite 13 heart', null, null]);
  assert.equal(page.settings.voiceSetting.get(), 'emma');
  server.voices = ['heart', 'emma'];
  await page.change({ engineVersion: 'full' });
  await page.sentenceEnds();
  assert.equal(await clipIn(page), 'kite 14 emma');
});

test('a note in either book makes the reading wait, also when its page is left', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.open('lamp');
  await page.change({ isWriting: true });
  assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'paused', 10], true]);
  await page.change({ isWriting: false });
  assert.deepEqual(now(page), ['kite', 'playing', 10]);
  await page.change({ isWriting: true });
  await page.change({ book: null, isWriting: false });
  assert.deepEqual([now(page), page.audioNow.paused, page.audioNow.loads], [['kite', 'playing', 10], false, 1]);
});

test('while it waits, the heard book stays the heard one', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.store.holdReading());
  await page.open('lamp');
  assert.deepEqual(now(page), ['kite', 'paused', 10]);
  await page.act(() => page.store.goOnReading());
  assert.deepEqual(now(page), ['kite', 'playing', 10]);
});

/** The same book with chapters that begin at these sentences. */
const withChapters = (id: string, starts: readonly number[]): OpenedDocument => ({ ...bookOf(id), toc: starts.map((sentenceId, at) => ({ id: at, title: `${at + 1}. Part ${at + 1}`, level: 1, sentenceId, pageIndex: 1 })) });
const MINUTE_MS = 60_000;
/** The clock of the sounds stands still until the test moves it. */
const standingClock = (t: TestContext) => {
  let now = 0;
  t.mock.method(performance, 'now', () => now);
  return (ms: number) => { now += ms; };
};
const sleepOf = ({ seen }: Page) => [seen.playback?.sleep.choice, seen.playback?.sleep.minutesLeft];

test('the sleep timer goes on over screens and into another book, and counts only what was heard', async (t) => {
  const pass = standingClock(t);
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.seen.playback?.sleep.choose(15));
  pass(5 * MINUTE_MS);
  await page.library();
  await page.open('lamp');
  await page.act(() => { page.store.listenTo(page.seen.book!); });
  assert.deepEqual([now(page), sleepOf(page)], [['lamp', 'playing', 20], [15, 10]]);
  await page.togglePlay();
  pass(30 * MINUTE_MS);
  await page.library();
  await page.open('boat');
  assert.deepEqual([now(page), sleepOf(page)], [['boat', 'paused', 30], [15, 10]], 'also into one that is only opened in place of a paused one');
  await page.togglePlay();
  pass(10 * MINUTE_MS);
  await page.sentenceEnds();
  assert.deepEqual([now(page), sleepOf(page), page.seen.message], [['boat', 'paused', 31], ['off', null], null]);
});

test('"end of chapter" means the chapter of the book that is heard now', async (t) => {
  server.texts.set('kite', withChapters('kite', [0, 40])).set('lamp', withChapters('lamp', [0, 22]));
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.seen.playback?.sleep.choose('chapter'));
  await page.open('lamp');
  await page.act(() => { page.store.listenTo(page.seen.book!); });
  await page.sentenceEnds();
  assert.deepEqual([now(page), sleepOf(page)], [['lamp', 'playing', 21], ['chapter', null]]);
  await page.sentenceEnds();
  assert.deepEqual([now(page), sleepOf(page)], [['lamp', 'paused', 22], ['off', null]]);
});

test('"end of chapter" goes off in a book without chapters, and says so', async (t) => {
  server.texts.set('kite', withChapters('kite', [0, 40]));
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.seen.playback?.sleep.choose('chapter'));
  await page.open('lamp');
  assert.deepEqual([sleepOf(page), page.seen.message], [['chapter', null], null], 'a look at it changes nothing');
  await page.act(() => { page.store.listenTo(page.seen.book!); });
  assert.deepEqual([now(page), sleepOf(page), page.seen.message], [['lamp', 'playing', 20], ['off', null], 'sleepOffNoChapters']);
});

test('the sleep timer survives a text that was made again, and ends with the removal of the heard book', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.seen.playback?.sleep.choose(30));
  server.texts.set('kite', { ...bookOf('kite', 'Line'), lastSentenceId: 14 });
  await page.act(() => page.readBookAgain('kite'));
  assert.deepEqual([now(page), sleepOf(page)], [['kite', 'playing', 14], [30, 30]]);
  await page.library();
  await page.act(() => { void page.store.stopHearing('lamp'); });
  assert.equal(sleepOf(page)[0], 30);
  await page.act(() => { void page.store.stopHearing('kite'); });
  await page.open('boat');
  assert.deepEqual(sleepOf(page), ['off', null]);
});

test('Space plays and pauses the heard book on every screen where a player is seen', async (t) => {
  const page = await openPage(t);
  let isUsed = false;
  const space = (target?: FakeElement) => page.act(() => { isUsed = pressKey(' ', target); });
  await space();
  assert.equal(isUsed, false, 'without a book it scrolls, as in any page');
  await page.open('kite');
  await page.library();
  await space();
  assert.deepEqual([isUsed, now(page)], [false, ['kite', 'paused', 10]], 'nobody begins a book by scrolling the library');
  await page.open('kite');
  await space();
  assert.deepEqual([isUsed, now(page)], [true, ['kite', 'playing', 10]]);
  await page.library();
  await space();
  assert.deepEqual([isUsed, now(page)], [true, ['kite', 'paused', 10]]);
  await space();
  await page.open('lamp');
  await space();
  assert.deepEqual([isUsed, now(page), page.seen.book?.id], [true, ['kite', 'paused', 10], 'lamp']);
});

test('Space is left to a field, a menu, a button reached with Tab and an open question; the settings let it through', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  const plays = async (target?: FakeElement) => {
    const before = page.seen.playback?.status;
    let isUsed = false;
    await page.act(() => { isUsed = pressKey(' ', target); });
    assert.equal(isUsed, page.seen.playback?.status !== before);
    return isUsed;
  };
  assert.deepEqual([await plays(new FakeElement('input')), await plays(new FakeElement('[role="menu"]'))], [false, false]);
  const button = new FakeElement('button');
  assert.deepEqual([await plays(button), button.hasFocus], [true, false], 'it was only clicked: it must not be pressed as well');
  await page.act(() => { pressKey('Tab'); });
  assert.equal(await plays(new FakeElement('button')), false);
  window.dispatchEvent(new Event('pointerdown'));

  const settings = new FakeElement('dialog:modal', '[data-player-keys]');
  openDialogs.push(settings);
  assert.equal(await plays(), true);
  openDialogs.push(new FakeElement('dialog:modal'));
  assert.equal(await plays(), false, 'a question over the settings');
  openDialogs.shift();
  assert.equal(await plays(), false);
});

test('a removed book stops for good once its place is saved; another one goes on', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  await page.sentenceEnds();
  await page.act(() => { void page.store.stopHearing('lamp'); });
  assert.deepEqual(now(page), ['kite', 'playing', 11]);
  let savedBefore: string[] = [];
  await page.act(() => { void page.store.stopHearing('kite').then(() => { savedBefore = told('saved'); }); });
  assert.equal(savedBefore.at(-1), 'saved kite 11 heard');
  assert.deepEqual([page.seen.heard, page.seen.playback, page.audioNow.paused, page.audioNow.src, told('stop')], [null, null, true, null, ['stop kite']]);
  assert.deepEqual([mediaSession.metadata, mediaSession.playbackState, sessionValues.getItem('lectrice.heardBook')], [null, 'none', null]);
});

test('another name shows in the player without a break, whether it was given in the library or came with a backup', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.store.renameBook('kite', 'Wind'));
  assert.deepEqual([mediaSession.metadata?.title, page.seen.book?.title], ['Wind', 'Wind']);
  await page.open('lamp');
  server.names.set('kite', 'Storm').set('lamp', 'Light');
  await page.change({ namesVersion: 1 });
  assert.deepEqual([mediaSession.metadata?.title, page.seen.book?.title], ['Storm', 'Light']);
  assert.deepEqual([now(page), page.audioNow.paused, page.audioNow.loads], [['kite', 'playing', 10], false, 1]);
});

test('a text that was made again: the sentence goes on if it is still there, else the reading does at the place the server moved', async (t) => {
  const page = await openPage(t);
  await page.open('kite');
  await page.togglePlay();
  await page.library();
  await page.act(() => page.readBookAgain('lamp'));
  assert.deepEqual(told('open'), ['open kite']);
  await page.act(() => page.readBookAgain('kite'));
  assert.deepEqual([now(page), page.audioNow.paused, page.audioNow.loads], [['kite', 'playing', 10], false, 1]);
  server.texts.set('kite', { ...bookOf('kite', 'Line'), lastSentenceId: 14 });
  await page.act(() => page.readBookAgain('kite'));
  assert.deepEqual([now(page), await clipIn(page), page.seen.wasPlayed], [['kite', 'playing', 14], 'kite 14 heart', true]);
  assert.deepEqual(told('saved'), [], 'the old number means another sentence in the new text');
});

for (const [name, hash, expected] of [
  ['the library', '#/', { heard: ['kite', 'paused', 11], shown: undefined, opened: ['open kite'] }],
  ['its own page, loaded once', '#/read/kite', { heard: ['kite', 'paused', 11], shown: 'kite', opened: ['open kite'] }],
  ['the page of another book, which does not take its place', '#/read/lamp', { heard: ['kite', 'paused', 11], shown: 'lamp', opened: ['open kite', 'open lamp'] }],
] as const) {
  test(`after a reload the heard book is in the player again, paused at its place, on ${name}`, async (t) => {
    const before = await loadPage();
    await before.open('kite');
    await before.togglePlay();
    // On purpose. An end of its process: `pageEnd.test.ts`.
    window.dispatchEvent(new Event('pagehide'));
    const kept = sessionValues.getItem('lectrice.heardBook')!;
    await before.leave();
    sessionValues.setItem('lectrice.heardBook', kept);
    server.told = [];
    server.texts.set('kite', { ...bookOf('kite'), lastSentenceId: 11, listenedAt: new Date().toISOString() });

    window.location.hash = hash;
    const page = await openPage(t);
    assert.deepEqual([now(page), page.seen.book?.id, page.seen.wasPlayed], [expected.heard, expected.shown, true]);
    assert.deepEqual(told('open').sort(), expected.opened);
    await page.togglePlay();
    assert.deepEqual([now(page), page.audioNow.paused], [['kite', 'playing', 11], false]);
    await page.togglePlay();
    await page.library();
    await page.open('lamp');
    assert.deepEqual(now(page), ['lamp', 'paused', 20], 'from then on a paused book gives way as always');
  });
}

for (const shown of [null, 'lamp']) {
  test(`a book that is removed while it is brought back after a reload is not in the player again${shown ? ', the shown one is' : ''}`, async (t) => {
    let arrives = () => {};
    server.slow.set('kite', new Promise((resolve) => { arrives = resolve; }));
    sessionValues.setItem('lectrice.heardBook', JSON.stringify({ documentId: 'kite', wasPlayed: true }));
    window.location.hash = shown === null ? '#/' : `#/read/${shown}`;
    const page = await openPage(t);
    await page.act(() => { void page.store.stopHearing('kite'); });
    await page.act(arrives);
    assert.deepEqual([page.seen.heard, page.seen.wasPlayed], [shown, false]);
    const { documentId, wasPlayed } = JSON.parse(sessionValues.getItem('lectrice.heardBook') ?? '{}') as { documentId?: string; wasPlayed?: boolean };
    assert.deepEqual([documentId, wasPlayed], shown ? [shown, false] : [undefined, undefined]);
  });
}

test('the switch for footnotes is turned off while the last one is read, and nothing is read after it: the place stays near', async (t) => {
  const footnote = { id: 1, kind: 'footnote', spoken: false, pageIndex: 9, sentences: [{ id: SENTENCES, text: 'The end of the notes.', pageIndex: 9 }] } as const;
  const kite = bookOf('kite');
  server.texts.set('kite', { ...kite, blocks: [...kite.blocks, { ...footnote, sentences: [...footnote.sentences] }] });
  const page = await openPage(t);
  await page.act(() => page.settings.readAloudSetting.set({ skippedBlocks: false, footnotes: true }));
  await page.open('kite');
  await page.togglePlay();
  await page.act(() => page.seen.playback?.moveTo({ kind: 'jump', sentenceId: SENTENCES }));
  assert.deepEqual(now(page), ['kite', 'playing', SENTENCES]);
  await page.act(() => page.settings.readAloudSetting.set({ skippedBlocks: false, footnotes: false }));
  assert.deepEqual(now(page), ['kite', 'playing', SENTENCES - 1]);
});

test('a heard book that is gone after a reload makes room for the shown one', async (t) => {
  sessionValues.setItem('lectrice.heardBook', JSON.stringify({ documentId: 'kite', wasPlayed: true }));
  server.missing.add('kite');
  window.location.hash = '#/read/lamp';
  const page = await openPage(t);
  assert.deepEqual([now(page), page.seen.ownPlayback?.status, page.seen.wasPlayed], [['lamp', 'paused', 20], 'paused', false]);
});

for (const stored of ['{', '7', '{"documentId":5}', 'null']) {
  test(`what the window kept is never trusted: ${stored}`, async (t) => {
    sessionValues.setItem('lectrice.heardBook', stored);
    const page = await openPage(t);
    await page.open('lamp');
    assert.deepEqual(now(page), ['lamp', 'paused', 20]);
  });
}

/** The same numbers in every run. */
const randomFrom = (seed: number) => () => {
  seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
  return seed / 2_147_483_648;
};

test('a thousand moves through the app: the voice never pauses unless somebody asked for it', async (t) => {
  const MOVES = 1000;
  const VOICES = ['heart', 'emma', 'adam'];
  const random = randomFrom(7);
  const oneOf = <Value,>(values: readonly Value[]): Value => values[Math.floor(random() * values.length)];
  const page = await openPage(t);
  server.voices = VOICES;
  await page.open('kite');
  await page.togglePlay();
  const { audioNow: audio } = page;
  Object.assign(audio, { touchedWhileOpening: 0, waits: [] });
  let isToPlay = true;
  let count = 0;

  const moves: Record<string, () => Promise<void>> = {
    library: () => page.library(),
    'a book': () => page.open(oneOf(BOOKS)),
    'the sentence ends': () => page.sentenceEnds(),
    'the next one ends': () => page.sentenceEnds(),
    'a step': () => page.act(() => page.seen.playback?.moveTo({ kind: 'step', by: oneOf([1, -1]) })),
    'a jump': () => page.act(() => page.seen.playback?.moveTo({ kind: 'jump', sentenceId: Math.floor(random() * (SENTENCES - 10)) })),
    'another voice': () => page.act(() => page.settings.voiceSetting.set(oneOf(VOICES))),
    'another speed': () => page.act(() => page.settings.speedSetting.set(oneOf([75, 100, 150, 200]))),
    'code aloud or not': () => page.act(() => page.settings.readAloudSetting.set({ skippedBlocks: random() < 0.5, footnotes: false })),
    'another model': () => page.change({ engineVersion: `engine ${count += 1}` }),
    'a restored backup': () => page.change({ namesVersion: count += 1 }),
    'another name': () => page.act(() => page.store.renameBook(oneOf(BOOKS), `Name ${count += 1}`)),
    'its PDF again': () => page.act(() => page.readBookAgain(oneOf(BOOKS))),
    'another book is removed': () => page.act(() => { void page.store.stopHearing(BOOKS.find((id) => id !== page.seen.heard)!); }),
    'a note': async () => {
      if (page.screen.book === null) return;
      await page.change({ isWriting: true });
      assert.equal(audio.paused, true);
      await page.change({ isWriting: false });
    },
    'a sample': async () => {
      await page.act(() => page.store.holdReading());
      assert.equal(audio.paused, true);
      await page.act(() => page.store.goOnReading());
    },
    'listen to the shown book': async () => {
      const { book, ownPlayback } = page.seen;
      if (book === null || ownPlayback !== null) return;
      await page.act(() => { page.store.listenTo(book, oneOf([null, 5, 17])); });
      isToPlay = true;
    },
    'play or pause': () => page.act(() => {
      if (page.store.togglePlay()) isToPlay = !isToPlay;
    }),
  };
  const done: string[] = [];
  for (let move = 0; move < MOVES; move += 1) {
    const name = oneOf(Object.keys(moves));
    done.push(name);
    const { heard } = page.seen;
    const wasToPlay = isToPlay;
    await moves[name]();
    // Its end stops a book, too: it is begun again.
    if (page.seen.playback?.status === 'ended') await page.togglePlay();
    const trail = `after ${done.slice(-6).join(', ')} (move ${move})`;
    assert.deepEqual([page.seen.playback?.status, audio.paused], isToPlay ? ['playing', false] : ['paused', true], trail);
    if (isToPlay) assert.match(String(await clipIn(page)), new RegExp(`^${page.seen.heard} ${page.seen.playback?.currentSentenceId} `), trail);
    if (wasToPlay && name !== 'listen to the shown book') assert.equal(page.seen.heard, heard, `another book is heard ${trail}`);
  }
  assert.deepEqual([FakeAudio.current === audio, audio.touchedWhileOpening], [true, 0]);
  assert.ok(Math.max(...audio.waits) < 50, `a clip stood ${Math.max(...audio.waits)} ms before its first play()`);
});
