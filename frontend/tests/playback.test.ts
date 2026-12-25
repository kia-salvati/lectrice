import { FakeAudio, mediaSession, pressMediaKey, storage } from './harness/browser.ts';
import { readFileSync } from 'node:fs';
import { resolveObjectURL } from 'node:buffer';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { nothing, refused, serve } from './harness/server.ts';
import type { SleepChoice } from '../src/utils/sleepTimer.ts';
import type { Block, OpenedDocument, Sentence } from '../src/types/document.ts';

/** No place is written sooner after the one before. */
const SAVE_INTERVAL_MS = 500;
const FULL = refused('StorageFull', 4004, "There isn't enough free space.", 507);
/** Fine enough for the shortest timer of the page. */
const CLOCK_STEP_MS = 100;
const MINUTE_MS = 60_000;
const OPENED_AT = Date.parse('2026-12-23T18:00:00Z');
/** For the book's `listenedAt`. */
const minutesBefore = (minutes: number): string => new Date(OPENED_AT - minutes * MINUTE_MS).toISOString();

const app = await openApp();
after(() => app.close());
const { readAloudSetting, speedSetting, stepBackSetting } = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');
const { usePlayback } = await app.load<typeof import('../src/hooks/usePlayback.ts')>('/src/hooks/usePlayback.ts');

const sentence = (id: number): Sentence => ({ id, text: `Sentence number ${id}.`, pageIndex: id < 9 ? 1 : 2 });

/** Read by default: 0 1 2 3 · 4 (the cue "Code example.") · 7 · 9 10 11. */
const BLOCKS: Block[] = [
  { id: 0, kind: 'heading', level: 1, pageIndex: 1, sentences: [sentence(0)] },
  { id: 1, kind: 'paragraph', pageIndex: 1, sentences: [sentence(1), sentence(2), sentence(3)] },
  { id: 2, kind: 'code', spoken: false, pageIndex: 1, text: 'light(lamp)', cue: sentence(4), sentences: [sentence(5), sentence(6)] },
  { id: 3, kind: 'paragraph', pageIndex: 1, sentences: [sentence(7)] },
  { id: 4, kind: 'footnote', spoken: false, pageIndex: 1, sentences: [sentence(8)] },
  { id: 5, kind: 'heading', level: 1, pageIndex: 2, sentences: [sentence(9)] },
  { id: 6, kind: 'paragraph', pageIndex: 2, sentences: [sentence(10), sentence(11)] },
];
const CODE_BLOCK = 2;
const FIRST = 0;
const LAST = 11;

const bookAt = (lastSentenceId: number | null, listenedAt: string | null = null): OpenedDocument => ({
  id: 'lamp-book',
  title: 'The Lamp and the Boat',
  sourceFileName: 'lamp.pdf',
  pageCount: 2,
  cleanerVersion: 1,
  pages: [],
  toc: [{ id: 0, title: '1. The Lamp', level: 1, sentenceId: 0, pageIndex: 1 }, { id: 1, title: '2. The Boat', level: 1, sentenceId: 9, pageIndex: 2 }],
  blocks: BLOCKS,
  lastSentenceId,
  listenedAt,
});

interface AudioRequest { sentenceId: number; voice: string; rate: string; code: string; footnotes: string; }

/** The server's side: which audio was asked for, in order, and which places were saved. */
const server = {
  audio: [] as AudioRequest[],
  /** How often the read-ahead was stopped. */
  stops: 0,
  saved: [] as [sentenceId: number, listened: boolean][],
  /** The answer to every place that is sent. */
  refusal: null as ReturnType<typeof refused> | null,
  savingTakes: null as (() => Promise<void>) | null,
  failing: new Map<number, ReturnType<typeof refused>>(),
  slow: new Map<number, Promise<void>>(),
};

beforeEach(() => {
  speedSetting.set(100);
  readAloudSetting.set({ skippedBlocks: false, footnotes: false });
  stepBackSetting.set('on');
  storage.clear();
  server.audio = [];
  server.stops = 0;
  server.saved = [];
  server.refusal = null;
  server.savingTakes = null;
  server.failing.clear();
  server.slow.clear();
  if (FakeAudio.current) Object.assign(FakeAudio.current, { opensByHand: false, touchedWhileOpening: 0, loads: 0, duration: 10, currentTime: 0, readyState: 4, volume: 1, soundsAtOnce: true, waits: [] });
  serve(async ({ method, url, init }) => {
    const audio = /\/documents\/lamp-book\/sentences\/(\d+)\/audio$/.exec(url.pathname);
    if (audio) {
      const sentenceId = Number(audio[1]);
      const query = url.searchParams;
      server.audio.push({ sentenceId, voice: query.get('voice') ?? '', rate: query.get('rate') ?? '', code: query.get('readSkipped') ?? '', footnotes: query.get('readFootnotes') ?? '' });
      await server.slow.get(sentenceId);
      return server.failing.get(sentenceId) ?? { status: 200, body: `wav ${sentenceId}` };
    }
    if (`${method} ${url.pathname}` === 'DELETE /api/documents/lamp-book/read-ahead') {
      server.stops += 1;
      return nothing;
    }
    assert.equal(`${method} ${url.pathname}`, 'PUT /api/documents/lamp-book/position');
    const { sentenceId, listened } = JSON.parse(String(init.body)) as { sentenceId: number; listened: boolean };
    server.saved.push([sentenceId, listened]);
    await server.savingTakes?.();
    return server.refusal ?? nothing;
  });
});

const askedFor = (): number[] => server.audio.map((request) => request.sentenceId);

interface ReaderOptions { at?: number | null; listenedAt?: string | null; voiceId?: string | null; canPlay?: boolean; }

/** A reader with the book open. The clock stands still until `wait`. A second one in a test starts again at `OPENED_AT`. */
const openReader = async (t: TestContext, { at = null, listenedAt = null, voiceId = 'heart', canPlay = true }: ReaderOptions = {}) => {
  t.mock.timers.reset();
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval', 'Date'], now: OPENED_AT });
  let clock = 0;
  t.mock.method(performance, 'now', () => clock);
  let engineFailures = 0;
  const onEngineUnavailable = () => { engineFailures += 1; };
  let props = { document: bookAt(at, listenedAt), voiceId, canPlay, onEngineUnavailable };
  const hook = await renderHook(usePlayback, props);
  t.after(() => hook.unmount());
  const act = (action: (playback: typeof hook.now) => void) => hook.after(() => action(hook.now));
  const audio = FakeAudio.current;
  return {
    get now() { return hook.now; },
    get engineFailures() { return engineFailures; },
    audio,
    act,
    togglePlay: () => act((playback) => playback.togglePlay()),
    next: () => act((playback) => playback.moveTo({ kind: 'step', by: 1 })),
    previous: () => act((playback) => playback.moveTo({ kind: 'step', by: -1 })),
    pressSentence: (sentenceId: number) => act((playback) => playback.moveTo({ kind: 'jump', sentenceId })),
    pressBlock: (blockIndex: number) => act((playback) => playback.moveTo({ kind: 'jump', blockIndex })),
    slideTo: (position: number) => act((playback) => playback.moveTo({ kind: 'jump', position })),
    back: () => act((playback) => playback.moveTo({ kind: 'back' })),
    /** The element has played its sentence to the end. */
    sentenceEnds: () => hook.after(() => { audio.dispatchEvent(new Event('ended')); }),
    wait: (ms: number) => hook.after(() => {
      const end = clock + ms;
      while (clock < end) {
        const step = Math.min(CLOCK_STEP_MS, end - clock);
        clock += step;
        t.mock.timers.tick(step);
      }
    }),
    /** Time passes, but the browser runs no timer: a hidden window. */
    waitHidden: (ms: number) => { clock += ms; },
    sleepAfter: (choice: SleepChoice) => act((playback) => playback.sleep.choose(choice)),
    change: (next: Partial<typeof props>) => {
      props = { ...props, ...next };
      return hook.rerender(props);
    },
    leave: () => hook.unmount(),
  };
};

/** The clip in the element, as the server sent it; null when it is empty. */
const clipIn = (audio: FakeAudio): Promise<string> | null => audio.src === null ? null : resolveObjectURL(audio.src)?.text() ?? Promise.resolve('let go of');

const pressMediaKeyIn = (reader: Awaited<ReturnType<typeof openReader>>, key: 'pause') => reader.act(() => pressMediaKey(key));

const place = (reader: Awaited<ReturnType<typeof openReader>>) => ({ at: reader.now.currentSentenceId, status: reader.now.status });

test('a book opens at its saved place, paused, with that sentence asked for before the next two', async (t) => {
  const reader = await openReader(t, { at: 2 });
  assert.deepEqual(place(reader), { at: 2, status: 'paused' });
  assert.deepEqual(askedFor(), [2, 3, 4]);
  assert.equal(reader.audio.paused, true);
  assert.deepEqual([reader.now.position, reader.now.playableCount, reader.now.currentBlockIndex, reader.now.currentPageIndex], [2, 9, 1, 1]);
});

test('a book without a place starts at its first sentence, and just opening it saves nothing', async (t) => {
  const reader = await openReader(t);
  assert.equal(reader.now.currentSentenceId, FIRST);
  await reader.wait(SAVE_INTERVAL_MS);
  await reader.leave();
  assert.deepEqual(server.saved, []);
});

test('play and pause', async (t) => {
  const reader = await openReader(t, { at: 2 });
  await reader.togglePlay();
  assert.deepEqual(place(reader), { at: 2, status: 'playing' });
  assert.equal(reader.audio.paused, false);
  await reader.togglePlay();
  assert.deepEqual(place(reader), { at: 2, status: 'paused' });
  assert.equal(reader.audio.paused, true);
  assert.equal(reader.audio.loads, 1);
});

test('play is refused until the engine and a voice are there, and nothing is asked for meanwhile', async (t) => {
  const reader = await openReader(t, { canPlay: false });
  await reader.togglePlay();
  assert.equal(reader.now.status, 'paused');
  await reader.change({ canPlay: true, voiceId: null });
  await reader.togglePlay();
  assert.equal(reader.now.status, 'paused');
  assert.deepEqual(askedFor(), []);
  await reader.change({ voiceId: 'heart' });
  await reader.togglePlay();
  assert.equal(reader.now.status, 'playing');
});

test('playback goes on by itself, says "preparing" while the next sentence is not there, and ends after the last one', async (t) => {
  let answer = () => {};
  server.slow.set(LAST, new Promise((resolve) => { answer = resolve; }));
  const reader = await openReader(t, { at: 10 });
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), reader.audio.paused], [{ at: LAST, status: 'preparing' }, true]);
  await reader.act(answer);
  assert.deepEqual(place(reader), { at: LAST, status: 'playing' });
  assert.equal(reader.audio.paused, false);
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: LAST, status: 'ended' });
});

test('play after the end starts the book over', async (t) => {
  const reader = await openReader(t, { at: LAST });
  await reader.togglePlay();
  await reader.sentenceEnds();
  await reader.togglePlay();
  assert.deepEqual(place(reader), { at: FIRST, status: 'playing' });
});

test('next and previous step in playing order and leave play or pause as it was', async (t) => {
  const reader = await openReader(t, { at: 3 });
  await reader.next();
  assert.deepEqual(place(reader), { at: 4, status: 'paused' });
  await reader.next();
  assert.equal(reader.now.currentSentenceId, 7);
  await reader.togglePlay();
  await reader.previous();
  assert.deepEqual(place(reader), { at: 4, status: 'playing' });
  assert.equal(reader.audio.paused, false);
});

test('there is nothing before the first sentence or after the last', async (t) => {
  const reader = await openReader(t);
  await reader.previous();
  assert.equal(reader.now.currentSentenceId, FIRST);
  await reader.slideTo(8);
  await reader.next();
  assert.equal(reader.now.currentSentenceId, LAST);
});

test('previous after the end goes back into the book, paused; next stays at the end', async (t) => {
  const reader = await openReader(t, { at: LAST });
  await reader.togglePlay();
  await reader.sentenceEnds();
  await reader.next();
  assert.deepEqual(place(reader), { at: LAST, status: 'ended' });
  await reader.previous();
  assert.deepEqual(place(reader), { at: 10, status: 'paused' });
});

test('a press on a sentence, a skipped block, the slider or a chapter jumps there', async (t) => {
  const reader = await openReader(t);
  await reader.pressSentence(3);
  assert.deepEqual(place(reader), { at: 3, status: 'paused' });
  await reader.pressBlock(CODE_BLOCK);
  assert.equal(reader.now.currentSentenceId, 4);
  await reader.slideTo(5);
  assert.equal(reader.now.currentSentenceId, 7);
  await reader.pressSentence(bookAt(null).toc[1].sentenceId);
  assert.deepEqual([reader.now.currentSentenceId, reader.now.currentPageIndex], [9, 2]);
  await reader.pressSentence(8);
  assert.equal(reader.now.currentSentenceId, 9, 'a footnote that is not read leads to the next sentence');
});

test('a jump while playing plays on from there', async (t) => {
  const reader = await openReader(t);
  await reader.togglePlay();
  await reader.pressSentence(10);
  assert.deepEqual(place(reader), { at: 10, status: 'playing' });
  assert.equal(reader.audio.paused, false);
  assert.deepEqual(askedFor().slice(-2), [10, 11]);
});

test('the speed changes what plays now, what loads next, the requests and the time left, never the place', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  const before = reader.now.secondsLeft;
  await reader.act((playback) => playback.setSpeedPercent(200));
  assert.deepEqual(place(reader), { at: 1, status: 'playing' });
  assert.equal(reader.audio.playbackRate, 2);
  assert.equal(reader.audio.loads, 1);
  assert.equal(reader.now.secondsLeft, before / 2);
  await reader.sentenceEnds();
  assert.equal(reader.audio.playbackRate, 2);
  assert.equal(server.audio.at(-1)?.rate, '2');
});

test('the speed is kept for the next book, in steps of 0.05', async (t) => {
  const reader = await openReader(t);
  await reader.act((playback) => playback.setSpeedPercent(115));
  assert.deepEqual([reader.audio.playbackRate, storage.getItem('lectrice.speed')], [1.15, '115']);
  await reader.leave();
  const nextBook = await renderHook(usePlayback, { document: bookAt(null), voiceId: 'heart', canPlay: true, onEngineUnavailable: () => {} });
  assert.deepEqual([nextBook.now.speedPercent, FakeAudio.current.playbackRate, server.audio.at(-1)?.rate], [115, 1.15, '1.15']);
  await nextBook.unmount();
});

test('a new voice is heard from the next sentence on; the one playing goes on', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  server.audio = [];
  await reader.change({ voiceId: 'emma' });
  assert.deepEqual(place(reader), { at: 1, status: 'playing' });
  assert.deepEqual([reader.audio.loads, reader.audio.paused], [1, false]);
  assert.deepEqual(server.audio.map(({ sentenceId, voice }) => [sentenceId, voice]), [[2, 'emma'], [3, 'emma']]);
  await reader.sentenceEnds();
  assert.deepEqual([reader.now.currentSentenceId, reader.audio.loads, reader.audio.paused], [2, 2, false]);
});

test('"code & tables" turns a cue into its code and back, and is kept for the next book', async (t) => {
  const reader = await openReader(t, { at: 4 });
  await reader.act((playback) => playback.setReadAloud({ skippedBlocks: true, footnotes: false }));
  assert.equal(reader.now.currentSentenceId, 5);
  assert.equal(server.audio.at(-1)?.code, 'true');
  await reader.act((playback) => playback.setReadAloud({ skippedBlocks: false, footnotes: false }));
  assert.equal(reader.now.currentSentenceId, 4);
  await reader.act((playback) => playback.setReadAloud({ skippedBlocks: true, footnotes: true }));
  await reader.leave();
  const nextBook = await renderHook(usePlayback, { document: bookAt(null), voiceId: 'heart', canPlay: true, onEngineUnavailable: () => {} });
  assert.deepEqual(nextBook.now.readAloud, { skippedBlocks: true, footnotes: true });
  await nextBook.unmount();
});

test('"footnotes" adds the footnote where it stands, without stopping the sentence that plays', async (t) => {
  const reader = await openReader(t, { at: 7 });
  await reader.togglePlay();
  await reader.act((playback) => playback.setReadAloud({ skippedBlocks: false, footnotes: true }));
  assert.deepEqual([reader.now.currentSentenceId, reader.audio.loads, reader.audio.paused], [7, 1, false]);
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 8, status: 'playing' });
});

test('the place is saved at each move, on pause, when the page hides and when the book closes, with whether it was heard', async (t) => {
  const reader = await openReader(t, { at: 0 });
  await reader.next();
  assert.deepEqual(server.saved, [[1, false]]);
  await reader.next();
  await reader.next();
  await reader.wait(SAVE_INTERVAL_MS - 1);
  assert.deepEqual(server.saved, [[1, false]]);
  await reader.wait(1);
  assert.deepEqual(server.saved, [[1, false], [3, false]], 'quick moves are written together');

  await reader.wait(SAVE_INTERVAL_MS);
  server.saved = [];
  await reader.togglePlay();
  await reader.next();
  await reader.togglePlay();
  assert.deepEqual(server.saved, [[4, true], [4, true]], 'the pause is the time it was heard last');

  server.saved = [];
  await reader.next();
  await reader.act(() => { window.dispatchEvent(new Event('pagehide')); });
  assert.deepEqual(server.saved, [[7, false]]);

  server.saved = [];
  await reader.pressSentence(10);
  await reader.leave();
  assert.deepEqual(server.saved, [[10, false]]);
});

test('however short the sentences are, the saved place is the one that plays', async (t) => {
  const reader = await openReader(t);
  await reader.togglePlay();
  for (const [passed, sentenceId] of reader.now.order.sentenceIds.entries()) {
    assert.equal(reader.now.currentSentenceId, sentenceId);
    await reader.wait(1000);
    if (passed > 0) assert.deepEqual(server.saved.at(-1), [sentenceId, true]);
    assert.equal(server.saved.length, passed, 'one write for each');
    await reader.sentenceEnds();
  }
});

test('places are written one after the other, the newest last', async (t) => {
  const answers: (() => void)[] = [];
  server.savingTakes = () => new Promise((resolve) => { answers.push(resolve); });
  const reader = await openReader(t);
  await reader.togglePlay();
  await reader.sentenceEnds();
  await reader.sentenceEnds();
  await reader.sentenceEnds();
  await reader.wait(SAVE_INTERVAL_MS * 4);
  assert.deepEqual(server.saved, [[1, true]]);
  await reader.act(() => answers[0]());
  assert.deepEqual(server.saved, [[1, true], [3, true]]);
});

test('a place that a full disk refuses is said once, tried again at every sentence, and over when one is saved', async (t) => {
  t.mock.method(console, 'warn', () => {});
  server.refusal = FULL;
  const reader = await openReader(t);
  assert.equal(reader.now.placeProblem, null, 'opening a book saves nothing');
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.match(reader.now.placeProblem ?? '', /^Your place is not being saved\. There isn't enough free space\./);
  await reader.act((playback) => playback.dismissPlaceProblem());
  await reader.wait(SAVE_INTERVAL_MS * 4);
  assert.equal(server.saved.length, 1, 'not again while nothing moves');
  await reader.sentenceEnds();
  assert.deepEqual([server.saved.length, reader.now.placeProblem], [2, null], 'said already');

  server.refusal = null;
  await reader.togglePlay();
  assert.deepEqual(server.saved.at(-1), [2, true]);
  server.refusal = FULL;
  await reader.wait(SAVE_INTERVAL_MS);
  await reader.next();
  assert.notEqual(reader.now.placeProblem, null, 'full again');
  server.refusal = null;
  await reader.wait(SAVE_INTERVAL_MS);
  await reader.next();
  assert.equal(reader.now.placeProblem, null);
});

test('a place that was refused is sent again when the book closes', async (t) => {
  t.mock.method(console, 'warn', () => {});
  server.refusal = FULL;
  const reader = await openReader(t);
  await reader.next();
  server.refusal = null;
  await reader.leave();
  assert.deepEqual(server.saved, [[1, false], [1, false]]);
});

test('a place that is saved already is sent again only when it was heard since', async (t) => {
  const reader = await openReader(t);
  await reader.next();
  assert.deepEqual(server.saved, [[1, false]]);
  await reader.togglePlay();
  await reader.togglePlay();
  assert.deepEqual(server.saved, [[1, false], [1, true]]);
  await reader.leave();
  assert.equal(server.saved.length, 2);
});

test('pausing at the same sentence once more saves the new time', async (t) => {
  const reader = await openReader(t, { at: 3, listenedAt: minutesBefore(1) });
  await reader.leave();
  assert.deepEqual(server.saved, []);
  const again = await openReader(t, { at: 3, listenedAt: minutesBefore(1) });
  await again.togglePlay();
  await again.togglePlay();
  assert.deepEqual(server.saved, [[3, true]]);
});

test('a sentence whose audio fails stops playback; it can be tried again or skipped', async (t) => {
  t.mock.method(console, 'error', () => {});
  t.mock.method(console, 'warn', () => {});
  server.failing.set(3, refused('SpeechSynthesisFailed', 2003, 'Speech generation failed.', 500));
  const reader = await openReader(t, { at: 2 });
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), reader.now.audioError?.name], [{ at: 3, status: 'paused' }, 'SpeechSynthesisFailed']);

  await reader.act((playback) => playback.skipFailedSentence());
  assert.deepEqual([place(reader), reader.now.audioError], [{ at: 4, status: 'playing' }, null]);

  await reader.previous();
  assert.equal(reader.now.audioError?.name, 'SpeechSynthesisFailed');
  server.failing.clear();
  await reader.act((playback) => playback.retryAudio());
  assert.deepEqual([place(reader), reader.now.audioError], [{ at: 3, status: 'playing' }, null]);
});

for (const [name, press] of [
  ['Play', (reader) => reader.togglePlay()],
  ["the system's play key", (reader) => reader.act(() => pressMediaKey('play'))],
  ['a press on the same sentence and then Play', async (reader) => {
    await reader.pressSentence(3);
    await reader.togglePlay();
  }],
  ['a new voice and then Play', async (reader) => {
    await reader.change({ voiceId: 'emma' });
    await reader.togglePlay();
  }],
] satisfies [string, (reader: Awaited<ReturnType<typeof openReader>>) => Promise<void>][]) {
  test(`after a failed sentence, ${name} asks for its audio again and plays it`, async (t) => {
    t.mock.method(console, 'error', () => {});
    server.failing.set(3, refused('SpeechSynthesisFailed', 2003, 'Speech generation failed.', 500));
    const reader = await openReader(t, { at: 3 });
    assert.equal(reader.now.audioError?.name, 'SpeechSynthesisFailed');
    server.failing.clear();
    await press(reader);
    assert.deepEqual([place(reader), reader.now.audioError, reader.audio.paused], [{ at: 3, status: 'playing' }, null, false]);
  });
}

test('Play on a sentence that fails again says so again', async (t) => {
  t.mock.method(console, 'error', () => {});
  server.failing.set(3, refused('SpeechSynthesisFailed', 2003, 'Speech generation failed.', 500));
  const reader = await openReader(t, { at: 3 });
  await reader.togglePlay();
  assert.deepEqual([place(reader), reader.now.audioError?.name], [{ at: 3, status: 'paused' }, 'SpeechSynthesisFailed']);
});

test('Play while the audio is still being made waits for that one request', async (t) => {
  let answer = () => {};
  server.slow.set(3, new Promise((resolve) => { answer = resolve; }));
  const reader = await openReader(t, { at: 3 });
  await reader.togglePlay();
  assert.equal(reader.now.status, 'preparing');
  await reader.act(answer);
  assert.deepEqual([reader.now.status, reader.audio.loads, askedFor().filter((id) => id === 3).length], ['playing', 1, 1]);
});

test('a sound output that stops working is named, and Play tries it again', async (t) => {
  const reader = await openReader(t, { at: 3 });
  await reader.togglePlay();
  await reader.act(() => { reader.audio.dispatchEvent(new Event('error')); });
  assert.deepEqual([place(reader), reader.now.audioError?.name], [{ at: 3, status: 'paused' }, 'SoundOutputFailed']);
  for (const press of [() => reader.togglePlay(), async () => { await reader.pressSentence(3); await reader.togglePlay(); }]) {
    const { loads } = reader.audio;
    await press();
    assert.deepEqual([place(reader), reader.now.audioError, reader.audio.loads], [{ at: 3, status: 'playing' }, null, loads + 1], 'the element that failed plays nothing more');
    await reader.act(() => { reader.audio.dispatchEvent(new Event('error')); });
  }
});

test('audio the browser cannot play is an error, and moving on clears it', async (t) => {
  const reader = await openReader(t);
  await reader.togglePlay();
  reader.audio.readyState = 0;
  await reader.act(() => { reader.audio.dispatchEvent(new Event('error')); });
  assert.deepEqual([reader.now.status, reader.now.audioError?.name], ['paused', 'AudioPlaybackFailed']);
  await reader.next();
  assert.equal(reader.now.audioError, null);
});

test('an engine that fails is told to the engine, not shown as an audio error', async (t) => {
  t.mock.method(console, 'warn', () => {});
  server.failing.set(1, refused('SpeechEngineUnavailable', 2002, "The speech engine isn't available.", 503));
  const reader = await openReader(t);
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual([reader.engineFailures, reader.now.audioError, reader.now.status], [1, null, 'paused']);
  await reader.change({ canPlay: false });
  assert.equal(reader.now.status, 'paused');
});

test("the system's media keys play, pause and step", async (t) => {
  const reader = await openReader(t);
  assert.equal(mediaSession.metadata?.title, 'The Lamp and the Boat');
  await reader.act(() => pressMediaKey('play'));
  assert.deepEqual([reader.now.status, mediaSession.playbackState], ['playing', 'playing']);
  await reader.act(() => pressMediaKey('nexttrack'));
  assert.deepEqual(place(reader), { at: 1, status: 'playing' });
  await reader.act(() => pressMediaKey('previoustrack'));
  await reader.act(() => pressMediaKey('pause'));
  assert.deepEqual(place(reader), { at: 0, status: 'paused' });
});

const sleeping = (reader: Awaited<ReturnType<typeof openReader>>) => [reader.now.sleep.choice, reader.now.sleep.minutesLeft];

test('the sleep timer lets the sentence end, pauses at the next one and is off again', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  await reader.wait(14 * MINUTE_MS + 1000);
  assert.deepEqual(sleeping(reader), [15, 1]);
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 2, status: 'playing' });
  await reader.wait(MINUTE_MS);
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 2, status: 'playing' }, [15, 0]]);
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 3, status: 'paused' }, ['off', null]]);
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 4, status: 'playing' });
});

test('the sleep timer counts only while a sentence is heard', async (t) => {
  let answer = () => {};
  const reader = await openReader(t, { at: 1 });
  await reader.sleepAfter(30);
  await reader.wait(20 * MINUTE_MS);
  assert.deepEqual(sleeping(reader), [30, 30]);
  await reader.togglePlay();
  await reader.wait(10 * MINUTE_MS);
  await reader.togglePlay();
  await reader.wait(60 * MINUTE_MS);
  assert.deepEqual(sleeping(reader), [30, 20]);

  server.slow.set(10, new Promise((resolve) => { answer = resolve; }));
  await reader.pressSentence(10);
  await reader.togglePlay();
  assert.equal(reader.now.status, 'preparing');
  await reader.wait(5 * MINUTE_MS);
  await reader.act(answer);
  await reader.wait(1000);
  assert.deepEqual([reader.now.status, ...sleeping(reader)], ['playing', 30, 20]);
});

test('a hidden window whose timers sleep still stops at the end of the sentence', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  reader.waitHidden(15 * MINUTE_MS);
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 2, status: 'paused' });
});

test('the last three seconds fade, and the volume is full again after the pause', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  await reader.wait(15 * MINUTE_MS);
  assert.equal(reader.audio.volume, 1);
  reader.audio.currentTime = 8.5;
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(reader.audio.volume, 0.5);
  await reader.sentenceEnds();
  assert.deepEqual([reader.now.status, reader.audio.volume], ['paused', 1]);
});

test('a sentence in which the time will be up fades over its last three seconds, however late that is', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  // The test sentences are ten seconds long, and this one stands at its start.
  await reader.wait(15 * MINUTE_MS - 9000);
  assert.equal(reader.audio.volume, 1);
  reader.audio.currentTime = 8.5;
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(reader.audio.volume, 0.5, 'the time is not up yet');
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), reader.audio.volume, reader.now.sleep.choice], [{ at: 2, status: 'paused' }, 1, 'off']);
});

test('a short sentence at a high speed fades, too', async (t) => {
  speedSetting.set(200);
  const reader = await openReader(t, { at: 1 });
  reader.audio.duration = 3;
  await reader.togglePlay();
  await reader.sleepAfter(15);
  await reader.wait(15 * MINUTE_MS - 1400);
  await reader.sentenceEnds();
  assert.equal(reader.now.status, 'playing');
  reader.audio.currentTime = 1.5;
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(reader.audio.volume, 0.5);
  reader.audio.currentTime = 3;
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 3, status: 'paused' });
});

test('the last sentence of a chapter fades although its length is known only a moment after it starts', async (t) => {
  const reader = await openReader(t, { at: 3 });
  await reader.togglePlay();
  await reader.sleepAfter('chapter');
  await reader.sentenceEnds();
  reader.audio.duration = Number.NaN;
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 7, status: 'playing' });
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(reader.audio.volume, 1);
  reader.audio.duration = 10;
  await reader.wait(CLOCK_STEP_MS);
  reader.audio.currentTime = 8.5;
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(reader.audio.volume, 0.5);
});

test('picking the same minutes again starts them anew, and "off" stops the timer and its fade', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  await reader.wait(10 * MINUTE_MS);
  await reader.sleepAfter(15);
  assert.deepEqual(sleeping(reader), [15, 15]);
  await reader.wait(15 * MINUTE_MS);
  reader.audio.currentTime = 9;
  await reader.wait(CLOCK_STEP_MS);
  await reader.sleepAfter('off');
  assert.equal(reader.audio.volume, 1);
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 2, status: 'playing' });
});

test('the same minutes picked again in the last sentence let it play on at once', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  await reader.wait(15 * MINUTE_MS);
  await reader.sleepAfter(15);
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 2, status: 'playing' }, [15, 15]]);
});

test('"end of chapter" pauses before the first sentence of the next one, and follows a jump', async (t) => {
  const reader = await openReader(t, { at: 3 });
  assert.equal(reader.now.sleep.chapter?.number, '1');
  await reader.togglePlay();
  await reader.sleepAfter('chapter');
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 4, status: 'playing' });
  await reader.sentenceEnds();
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 9, status: 'paused' }, ['off', null]]);

  await reader.pressSentence(1);
  await reader.togglePlay();
  await reader.sleepAfter('chapter');
  await reader.pressSentence(10);
  assert.equal(reader.now.sleep.chapter?.number, '2');
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: LAST, status: 'playing' });
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: LAST, status: 'ended' }, ['off', null]]);
});

test('a book that ends before the time turns the timer off; another book starts without one', async (t) => {
  const reader = await openReader(t, { at: LAST });
  await reader.togglePlay();
  await reader.sleepAfter(60);
  await reader.sentenceEnds();
  assert.deepEqual([reader.now.status, ...sleeping(reader)], ['ended', 'off', null]);
});

test('the place after the timer is saved as heard', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  await reader.wait(15 * MINUTE_MS);
  await reader.sentenceEnds();
  await reader.wait(SAVE_INTERVAL_MS);
  assert.deepEqual(server.saved.at(-1), [2, true]);
});

const DAY_MS = 24 * 60 * MINUTE_MS;

test('Play after five minutes without listening starts a sentence earlier, after less it goes on where it was', async (t) => {
  const reader = await openReader(t, { at: 3 });
  await reader.togglePlay();
  await reader.togglePlay();
  await reader.wait(5 * MINUTE_MS - 1);
  await reader.togglePlay();
  assert.deepEqual([place(reader), reader.audio.loads], [{ at: 3, status: 'playing' }, 1]);
  await reader.togglePlay();
  await reader.wait(5 * MINUTE_MS);
  await reader.togglePlay();
  assert.deepEqual([place(reader), reader.audio.paused], [{ at: 1, status: 'playing' }, false], 'the test sentences are short, so it is two');
  assert.equal(reader.now.jumps.backTo, null);
});

test('the step back works after a restart, and from a media key', async (t) => {
  const reader = await openReader(t, { at: 11, listenedAt: minutesBefore(24 * 60) });
  await reader.act(() => pressMediaKey('play'));
  assert.deepEqual(place(reader), { at: 9, status: 'playing' });
});

test('the step back never crosses the start of a chapter', async (t) => {
  const inside = await openReader(t, { at: 10, listenedAt: minutesBefore(60) });
  await inside.togglePlay();
  assert.equal(inside.now.currentSentenceId, 9);
  await inside.leave();
  const atStart = await openReader(t, { at: 9, listenedAt: minutesBefore(60) });
  await atStart.togglePlay();
  assert.equal(atStart.now.currentSentenceId, 9);
});

test('no step back where nobody was listening', async (t) => {
  const moved = await openReader(t, { at: 3, listenedAt: minutesBefore(60) });
  await moved.next();
  await moved.previous();
  await moved.togglePlay();
  assert.equal(moved.now.currentSentenceId, 3, 'moved while paused');
  await moved.leave();

  const never = await openReader(t, { at: 3 });
  await never.togglePlay();
  assert.equal(never.now.currentSentenceId, 3, 'no time is known');
  await never.leave();

  const ahead = await openReader(t, { at: 3, listenedAt: minutesBefore(-60) });
  await ahead.togglePlay();
  assert.equal(ahead.now.currentSentenceId, 3, 'the clock was set back');
  await ahead.leave();

  stepBackSetting.set('off');
  const off = await openReader(t, { at: 3, listenedAt: minutesBefore(60) });
  await off.togglePlay();
  assert.equal(off.now.currentSentenceId, 3, 'switched off');
});

test('no step back right after a change of voice, speed or what is read aloud', async (t) => {
  const changes: [string, (reader: Awaited<ReturnType<typeof openReader>>) => Promise<void>][] = [
    ['voice', (reader) => reader.change({ voiceId: 'emma' })],
    ['speed', (reader) => reader.act((playback) => playback.setSpeedPercent(150))],
    ['read aloud', (reader) => reader.act((playback) => playback.setReadAloud({ skippedBlocks: false, footnotes: true }))],
  ];
  for (const [name, change] of changes) {
    const reader = await openReader(t, { at: 3, listenedAt: minutesBefore(60) });
    await change(reader);
    await reader.togglePlay();
    assert.equal(reader.now.currentSentenceId, 3, name);
    await reader.leave();
  }
});

test('the voice that comes in with the list is no change: the step back stays', async (t) => {
  const reader = await openReader(t, { at: 3, listenedAt: minutesBefore(60), voiceId: null });
  await reader.change({ voiceId: 'heart' });
  await reader.togglePlay();
  assert.equal(reader.now.currentSentenceId, 1);
});

test('a finished book starts over, however long ago', async (t) => {
  const reader = await openReader(t, { at: LAST });
  await reader.togglePlay();
  await reader.sentenceEnds();
  await reader.wait(5 * MINUTE_MS);
  await reader.togglePlay();
  assert.equal(reader.now.currentSentenceId, FIRST);
});

test('the evening after the sleep timer, Play steps back', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  reader.waitHidden(15 * MINUTE_MS);
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 2, status: 'paused' });
  await reader.leave();
  const [sentenceId, listened] = server.saved.at(-1) ?? [];
  assert.deepEqual([sentenceId, listened], [2, true]);
  const nextEvening = await openReader(t, { at: 2, listenedAt: new Date(OPENED_AT - DAY_MS).toISOString() });
  await nextEvening.togglePlay();
  assert.equal(nextEvening.now.currentSentenceId, 0);
});

test('back after a far jump leads to where the listening was, playing on or paused, and the next jump leads back there, too', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.pressSentence(3);
  assert.equal(reader.now.jumps.backTo, null, 'two sentences on is no jump to come back from');
  await reader.pressSentence(1);
  await reader.pressSentence(11);
  assert.deepEqual([reader.now.jumps.backTo, reader.now.backPageIndex], [1, 1]);
  await reader.back();
  assert.deepEqual([place(reader), reader.now.jumps.backTo, reader.now.backPageIndex], [{ at: 1, status: 'paused' }, null, null]);
  await reader.togglePlay();
  await reader.sentenceEnds();
  await reader.pressSentence(11);
  assert.equal(reader.now.jumps.backTo, 2, 'not 11, where nobody listened');
  await reader.back();
  assert.deepEqual([place(reader), reader.now.jumps.backTo], [{ at: 2, status: 'playing' }, null]);
});

test('half a minute of listening after a jump makes the new place the one to come back to', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.slideTo(8);
  await reader.togglePlay();
  await reader.wait(20_000);
  await reader.togglePlay();
  await reader.wait(60_000);
  assert.equal(reader.now.jumps.backTo, 1, 'paused time does not count');
  await reader.togglePlay();
  await reader.wait(9_900);
  assert.equal(reader.now.jumps.backTo, 1);
  await reader.wait(100);
  assert.equal(reader.now.jumps.backTo, null);
  await reader.pressSentence(1);
  assert.equal(reader.now.jumps.backTo, LAST);
});

test('a way back to a sentence that is no longer read leads to the next one that is', async (t) => {
  const reader = await openReader(t, { at: 7 });
  await reader.act((playback) => playback.setReadAloud({ skippedBlocks: false, footnotes: true }));
  await reader.pressSentence(8);
  await reader.pressSentence(0);
  assert.equal(reader.now.jumps.backTo, 8);
  await reader.act((playback) => playback.setReadAloud({ skippedBlocks: false, footnotes: false }));
  await reader.back();
  assert.equal(reader.now.currentSentenceId, 9);
});

type Meanwhile = 'play' | 'pause' | 'write' | 'step' | 'jump' | 'speed';
interface ResumeCase { name: string; only?: 'phone'; before: 'playing' | 'preparing' | 'paused'; meanwhile: Meanwhile[]; after: 'playing' | 'paused'; }
const resume = JSON.parse(readFileSync(new URL('../../shared-cases/note-resume.json', import.meta.url), 'utf8')) as { cases: ResumeCase[] };

for (const { name, before, meanwhile, after: expected } of resume.cases.filter(({ only }) => only !== 'phone')) {
  test(`reading waits for a note: ${name}`, async (t) => {
    if (before === 'preparing') server.slow.set(2, new Promise(() => {}));
    const reader = await openReader(t, { at: 2 });
    if (before !== 'paused') await reader.togglePlay();
    assert.equal(reader.now.status, before);
    const events: Record<Meanwhile, () => Promise<void>> = {
      play: async () => { if (reader.now.status === 'paused') await reader.togglePlay(); },
      pause: async () => pressMediaKeyIn(reader, 'pause'),
      write: () => reader.act((playback) => playback.waitForNote()),
      step: reader.next,
      jump: () => reader.pressSentence(10),
      speed: () => reader.act((playback) => playback.setSpeedPercent(150)),
    };
    await events.write();
    assert.equal(reader.now.status, 'paused');
    reader.audio.currentTime = 4;
    for (const event of meanwhile) await events[event]();
    await reader.act((playback) => playback.goOnAfterNote());
    assert.equal(reader.now.status === 'preparing' ? 'playing' : reader.now.status, expected);
    if (expected === 'playing' && before === 'playing') assert.deepEqual([reader.now.currentSentenceId, reader.audio.currentTime], [2, 4], 'in the middle of the sentence');
  });
}

test('the sleep timer stands still while a note is written, and the step back after a long note is the usual one', async (t) => {
  const reader = await openReader(t, { at: 3 });
  await reader.sleepAfter(15);
  await reader.togglePlay();
  await reader.wait(MINUTE_MS);
  await reader.act((playback) => playback.waitForNote());
  await reader.wait(6 * MINUTE_MS);
  assert.equal(reader.now.sleep.minutesLeft, 14);
  await reader.act((playback) => playback.goOnAfterNote());
  assert.deepEqual([reader.now.status, reader.now.sleep.minutesLeft], ['playing', 14]);
  assert.ok((reader.now.currentSentenceId ?? 3) < 3);
});

test('leaving a book ends its read-ahead; a voice change does not, and a book that never asked for sound says nothing', async (t) => {
  const reader = await openReader(t);
  await reader.togglePlay();
  await reader.change({ voiceId: 'adam' });
  assert.equal(server.stops, 0);
  await reader.leave();
  assert.equal(server.stops, 1);
  const silent = await openReader(t, { canPlay: false });
  await silent.leave();
  assert.equal(server.stops, 1);
});

type Reader = Awaited<ReturnType<typeof openReader>>;

/** All that can happen while the clip of sentence 3 is being opened in a book that plays, and the sentence that is heard then (null: none). */
const WHILE_OPENING: Record<string, { does: (reader: Reader) => Promise<void>; plays: number | null }> = {
  'the book is left': { does: (reader) => reader.leave(), plays: null },
  'next is pressed': { does: (reader) => reader.next(), plays: 4 },
  'next is pressed again and again': { does: async (reader) => { for (let press = 0; press < 4; press += 1) await reader.next(); }, plays: 10 },
  'next and at once previous': { does: async (reader) => { await reader.next(); await reader.previous(); }, plays: 3 },
  'a sentence far away is pressed': { does: (reader) => reader.pressSentence(LAST), plays: LAST },
  'another voice is picked, then next': { does: async (reader) => { await reader.change({ voiceId: 'adam' }); await reader.next(); }, plays: 4 },
  'the speed is changed': { does: (reader) => reader.act((playback) => playback.setSpeedPercent(150)), plays: 3 },
  '"code & tables" is turned on': { does: (reader) => reader.act((playback) => playback.setReadAloud({ skippedBlocks: true, footnotes: false })), plays: 3 },
  'it is paused': { does: (reader) => reader.togglePlay(), plays: null },
  'a note is written': { does: (reader) => reader.act((playback) => playback.waitForNote()), plays: null },
  'the engine fails': { does: (reader) => reader.change({ canPlay: false }), plays: null },
};

for (const [name, { does, plays }] of Object.entries(WHILE_OPENING)) {
  test(`a clip that is being opened stays in the element: ${name}`, async (t) => {
    const reader = await openReader(t, { at: 2 });
    await reader.togglePlay();
    const { audio } = reader;
    audio.opensByHand = true;
    await reader.sentenceEnds();
    assert.equal(audio.isOpening, true);
    await does(reader);
    assert.equal(audio.touchedWhileOpening, 0);
    assert.equal(await clipIn(audio), 'wav 3', 'its data is kept, too');
    if (plays !== 3) assert.equal(audio.paused, true, 'nothing more of it is heard');
    audio.opensByHand = false;
    await reader.act(() => audio.open());
    assert.equal(audio.touchedWhileOpening, 0);
    if (plays !== null) assert.deepEqual([await clipIn(audio), audio.paused, place(reader)], [`wav ${plays}`, false, { at: plays, status: 'playing' }]);
    else assert.equal(audio.paused, true);
  });
}

/** Every way to stand paused, and how Play goes on from there: the sentence, and whether it starts from its beginning. */
const STANDS_PAUSED: Record<string, { does: (reader: Reader) => Promise<void>; plays: number; fromItsStart: boolean }> = {
  'the book was opened': { does: () => Promise.resolve(), plays: 1, fromItsStart: true },
  'steps while paused': { does: async (reader) => { await reader.next(); await reader.next(); await reader.previous(); }, plays: 2, fromItsStart: true },
  'a jump while paused': { does: (reader) => reader.pressSentence(7), plays: 7, fromItsStart: true },
  'a pause in the middle of a sentence': { does: async (reader) => { await reader.togglePlay(); await hearsHalf(reader); await reader.togglePlay(); }, plays: 1, fromItsStart: false },
  'a pause before anything was heard': {
    does: async (reader) => {
      reader.audio.soundsAtOnce = false;
      await reader.togglePlay();
      await reader.togglePlay();
      reader.audio.soundsAtOnce = true;
    },
    plays: 1,
    fromItsStart: true,
  },
  'a pause, then a step away and back': {
    does: async (reader) => {
      await reader.togglePlay();
      await hearsHalf(reader);
      await reader.togglePlay();
      await reader.next();
      await reader.previous();
    },
    plays: 1,
    fromItsStart: true,
  },
  'a pause, then another speed': {
    does: async (reader) => {
      await reader.togglePlay();
      await hearsHalf(reader);
      await reader.togglePlay();
      await reader.act((playback) => playback.setSpeedPercent(150));
    },
    plays: 1,
    fromItsStart: false,
  },
  'a pause, then another voice': {
    does: async (reader) => {
      await reader.togglePlay();
      await hearsHalf(reader);
      await reader.togglePlay();
      await reader.change({ voiceId: 'emma' });
    },
    plays: 1,
    fromItsStart: false,
  },
  'another speed and voice before the first Play': {
    does: async (reader) => {
      await reader.act((playback) => playback.setSpeedPercent(150));
      await reader.change({ voiceId: 'emma' });
    },
    plays: 1,
    fromItsStart: true,
  },
  'the sleep timer': {
    does: async (reader) => {
      await reader.togglePlay();
      await reader.sleepAfter(15);
      await reader.wait(15 * MINUTE_MS);
      await reader.sentenceEnds();
    },
    plays: 2,
    fromItsStart: true,
  },
  'a note': { does: async (reader) => { await reader.togglePlay(); await hearsHalf(reader); await reader.act((playback) => playback.waitForNote()); }, plays: 1, fromItsStart: false },
  'an engine that was away': {
    does: async (reader) => {
      await reader.togglePlay();
      await hearsHalf(reader);
      await reader.togglePlay();
      await reader.change({ canPlay: false });
      await reader.change({ canPlay: true });
    },
    plays: 1,
    fromItsStart: false,
  },
};
const PAUSE_MS = 5000;
/** Until then Play is drawn only once the clip is open. */
const START_SHOWN_AFTER_MS = 250;
const HALF_SECONDS = 5;
const hearsHalf = (reader: Reader) => reader.act(() => { reader.audio.currentTime = HALF_SECONDS; });

for (const [name, { does, plays, fromItsStart }] of Object.entries(STANDS_PAUSED)) {
  test(`no clip waits in the element for its first play(): ${name}`, async (t) => {
    const reader = await openReader(t, { at: 1 });
    await does(reader);
    const { audio } = reader;
    assert.deepEqual([reader.now.status, audio.paused], ['paused', true]);
    audio.waits = [];
    const { loads } = audio;
    await reader.wait(PAUSE_MS);
    await reader.togglePlay();
    assert.deepEqual([place(reader), audio.paused, await clipIn(audio)], [{ at: plays, status: 'playing' }, false, `wav ${plays}`]);
    assert.deepEqual([audio.waits, audio.loads - loads], fromItsStart ? [[0], 1] : [[], 0]);
    if (!fromItsStart) assert.equal(audio.currentTime, HALF_SECONDS, 'it goes on where it was');
  });
}

test('Play opens the clip before anything is drawn anew, unless that takes long', async (t) => {
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  audio.opensByHand = true;
  await reader.togglePlay();
  assert.deepEqual([reader.now.status, audio.paused, await clipIn(audio)], ['paused', false, 'wav 1']);
  await reader.act(() => audio.open());
  assert.equal(reader.now.status, 'playing');
  await reader.togglePlay();
  await reader.next();
  await reader.togglePlay();
  await reader.wait(START_SHOWN_AFTER_MS - 1);
  assert.equal(reader.now.status, 'paused');
  await reader.wait(1);
  assert.equal(reader.now.status, 'playing');
  await reader.togglePlay();
  assert.deepEqual([reader.now.status, audio.paused], ['paused', true], 'and a second press pauses');
  await reader.act(() => audio.open());
});

test('a clip that stands at its end is over, although the browser does not say so', async (t) => {
  const warned = t.mock.method(console, 'warn', () => {});
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  await reader.togglePlay();
  audio.currentTime = audio.duration - 0.2;
  await reader.wait(5000);
  assert.deepEqual(place(reader), { at: 1, status: 'playing' }, 'it stands, but not at its end');
  audio.currentTime = audio.duration;
  await reader.wait(200);
  assert.deepEqual(place(reader), { at: 1, status: 'playing' }, 'the browser has a moment to say it');
  await reader.wait(400);
  assert.deepEqual([place(reader), audio.paused, await clipIn(audio), warned.mock.callCount()], [{ at: 2, status: 'playing' }, false, 'wav 2', 1]);
  await reader.togglePlay();
  audio.currentTime = audio.duration;
  await reader.wait(5000);
  assert.deepEqual(place(reader), { at: 2, status: 'paused' }, 'nothing goes on while it is paused');
});

test('a clip that comes while playback is paused waits outside the element, too', async (t) => {
  let answer = () => {};
  server.slow.set(3, new Promise((resolve) => { answer = resolve; }));
  const reader = await openReader(t, { at: 3 });
  await reader.togglePlay();
  await reader.togglePlay();
  await reader.act(answer);
  assert.deepEqual([place(reader), reader.audio.loads], [{ at: 3, status: 'paused' }, 0]);
  await reader.wait(PAUSE_MS);
  await reader.togglePlay();
  assert.deepEqual([place(reader), reader.audio.waits, askedFor().filter((id) => id === 3).length], [{ at: 3, status: 'playing' }, [0], 1]);
});

test('a book that is left while its clip is being opened makes no sound later, and the next book plays its own', async (t) => {
  const reader = await openReader(t, { at: 3 });
  const { audio } = reader;
  await reader.leave();
  audio.opensByHand = true;
  const second = await openReader(t, { at: 7 });
  await second.togglePlay();
  await second.leave();
  const third = await openReader(t, { at: 9 });
  assert.equal(third.audio, audio, 'one element for the life of the page');
  await third.togglePlay();
  await third.wait(START_SHOWN_AFTER_MS);
  assert.deepEqual([audio.touchedWhileOpening, audio.paused, third.now.status], [0, true, 'preparing']);
  await third.act(() => audio.open());
  assert.deepEqual([await clipIn(audio), audio.paused, third.now.status], ['wav 9', false, 'playing']);
  const lastUrl = String(audio.src);
  await third.leave();
  await third.act(() => audio.open());
  assert.deepEqual([clipIn(audio), audio.paused, audio.touchedWhileOpening], [null, true, 0]);
  assert.equal(resolveObjectURL(lastUrl), undefined, 'and its data is let go');
});

test('a clip that cannot be opened is a failure only while its sentence is the one to be read', async (t) => {
  const reader = await openReader(t, { at: 2 });
  await reader.togglePlay();
  const { audio } = reader;
  audio.opensByHand = true;
  await reader.sentenceEnds();
  await reader.next();
  await reader.act(() => {
    audio.isOpening = false;
    audio.dispatchEvent(new Event('error'));
  });
  assert.deepEqual([reader.now.audioError, place(reader), await clipIn(audio)], [null, { at: 4, status: 'playing' }, 'wav 4']);
  await reader.previous();
  await reader.act(() => audio.open());
  assert.deepEqual([place(reader), await clipIn(audio)], [{ at: 3, status: 'playing' }, 'wav 3'], 'going back asks for it again');
});
