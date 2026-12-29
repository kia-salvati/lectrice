import { FakeAudio, mediaSession, pressMediaKey, storage } from './harness/browser.ts';
import { readFileSync } from 'node:fs';
import { resolveObjectURL } from 'node:buffer';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { clipNamed, nameOf, sendClipsWithSound } from './harness/clips.ts';
import { openApp, renderHook } from './harness/hooks.ts';
import { nothing, refused, serve } from './harness/server.ts';
import { createSleepClock } from '../src/hooks/sleepClock.ts';
import type { SleepClock } from '../src/hooks/sleepClock.ts';
import { clipGapMs, isWebKitGtk } from '../src/utils/clipGap.ts';
import { sleepAfterPress } from '../src/utils/sleepTimer.ts';
import type { SleepChoice, SleepPress } from '../src/utils/sleepTimer.ts';
import { secondsLeft } from '../src/utils/playbackOrder.ts';
import type { Block, OpenedDocument, Sentence } from '../src/types/document.ts';

/** No place is written sooner after the one before. */
const SAVE_INTERVAL_MS = 500;
/** "Preparing audio…" is not shown for less. */
const PREPARING_SHOWN_AFTER_MS = 250;
const FULL = refused('StorageFull', 4004, "There isn't enough free space.", 507);
/** Fine enough for the shortest timer of the page. */
const CLOCK_STEP_MS = 100;
const MINUTE_MS = 60_000;
const SENTENCE_SECONDS = 10;
const OPENED_AT = Date.parse('2026-12-23T18:00:00Z');
/** For the book's `listenedAt`. */
const minutesBefore = (minutes: number): string => new Date(OPENED_AT - minutes * MINUTE_MS).toISOString();

/** There Play after a pause, and another speed, put what is left of the clip in as a new one: `playbackWebKitGtk.test.ts`. */
const PUTS_THE_REST_IN = isWebKitGtk(navigator.userAgent);
/** So long after the last change of the speed the voice follows there. */
const SPEED_SETTLES_MS = 150;
const GAP = String(clipGapMs(navigator.userAgent));
sendClipsWithSound();

const app = await openApp();
after(() => app.close());
const { pausesSetting, readAloudSetting, speedSetting, stepBackSetting, volumeSetting } = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');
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

interface AudioRequest { sentenceId: number; voice: string; rate: string; code: string; footnotes: string; pauses: string; gap: string; }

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
  /** Of these only so many requests fail; of others all. */
  failuresLeft: new Map<number, number>(),
  slow: new Map<number, Promise<void>>(),
  /** What the answers say about the pause at the end of their clips; null: nothing, as before core 0.6. */
  pauseHeader: null as string | null,
};

beforeEach(() => {
  speedSetting.set(100);
  readAloudSetting.set({ skippedBlocks: false, footnotes: false });
  stepBackSetting.set('on');
  volumeSetting.set(100);
  storage.clear();
  server.audio = [];
  server.stops = 0;
  server.saved = [];
  server.refusal = null;
  server.savingTakes = null;
  server.failing.clear();
  server.failuresLeft.clear();
  server.slow.clear();
  server.pauseHeader = null;
  pausesSetting.set('natural');
  if (FakeAudio.current) Object.assign(FakeAudio.current, { opensByHand: false, touchedWhileOpening: 0, loads: 0, duration: SENTENCE_SECONDS, currentTime: 0, readyState: 4, volume: 1, soundsAtOnce: true, stands: false, waits: [] });
  serve(async ({ method, url, init }) => {
    const audio = /\/documents\/lamp-book\/sentences\/(\d+)\/audio$/.exec(url.pathname);
    if (audio) {
      const sentenceId = Number(audio[1]);
      const query = url.searchParams;
      server.audio.push({ sentenceId, voice: query.get('voice') ?? '', rate: query.get('rate') ?? '', code: query.get('readSkipped') ?? '', footnotes: query.get('readFootnotes') ?? '', pauses: query.get('pauses') ?? '', gap: query.get('gap') ?? '' });
      await server.slow.get(sentenceId);
      const left = server.failuresLeft.get(sentenceId) ?? Infinity;
      server.failuresLeft.set(sentenceId, left - 1);
      return (left > 0 ? server.failing.get(sentenceId) : undefined) ?? { status: 200, body: clipNamed(`wav ${sentenceId}`), headers: server.pauseHeader === null ? {} : { 'x-pause-ms': server.pauseHeader } };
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

interface ReaderOptions { sleepClock?: SleepClock; at?: number | null; listenedAt?: string | null; voiceId?: string | null; canPlay?: boolean; }

const NO_TROUBLE = { onEngineUnavailable: () => {}, onVoiceUnknown: () => Promise.resolve(), onBookOutdated: () => Promise.resolve(), onSentenceLeftOut: () => {} };

/** A reader with the book open. The clock stands still until `wait`. A second one in a test starts again at `OPENED_AT`. */
const openReader = async (t: TestContext, { sleepClock = createSleepClock(), at = null, listenedAt = null, voiceId = 'heart', canPlay = true }: ReaderOptions = {}) => {
  t.mock.timers.reset();
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval', 'Date'], now: OPENED_AT });
  let clock = 0;
  t.mock.method(performance, 'now', () => clock);
  let engineFailures = 0;
  const onEngineUnavailable = () => { engineFailures += 1; };
  let leftOut = 0;
  let props = {
    sleepClock,
    document: bookAt(at, listenedAt),
    voiceId,
    canPlay,
    ...NO_TROUBLE,
    onEngineUnavailable,
    onSentenceLeftOut: () => { leftOut += 1; },
  };
  const drawn: string[] = [];
  const hook = await renderHook((given: typeof props) => {
    const playback = usePlayback(given);
    drawn.push(playback.status);
    return playback;
  }, props);
  t.after(() => hook.unmount());
  const act = (action: (playback: typeof hook.now) => void) => hook.after(() => action(hook.now));
  const audio = FakeAudio.current;
  return {
    get now() { return hook.now; },
    /** The status of every render. */
    drawn,
    get engineFailures() { return engineFailures; },
    /** How many sentences the listener was told about. */
    get leftOut() { return leftOut; },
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

type Reader = Awaited<ReturnType<typeof openReader>>;

/** The clip in the element, as the server sent it; null when it is empty. */
const clipIn = (audio: FakeAudio): Promise<string> | null => {
  if (audio.src === null) return null;
  const clip = resolveObjectURL(audio.src);
  return clip === undefined ? Promise.resolve('let go of') : nameOf(clip as Blob);
};

/** Where in its sentence the voice is, in seconds. The element may hold only the rest of it. */
const heardUpTo = (audio: FakeAudio): number => Number((SENTENCE_SECONDS - (audio.clipSeconds - audio.currentTime)).toFixed(3));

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
  await reader.wait(PREPARING_SHOWN_AFTER_MS);
  assert.deepEqual([place(reader), reader.audio.paused], [{ at: LAST, status: 'preparing' }, true]);
  await reader.act(answer);
  assert.deepEqual(place(reader), { at: LAST, status: 'playing' });
  assert.equal(reader.audio.paused, false);
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: LAST, status: 'ended' });
});

test('the moment between two clips is not drawn, so a button that is being pressed stays as it is; a longer wait is', async (t) => {
  let answer = () => {};
  server.slow.set(4, new Promise((resolve) => { answer = resolve; }));
  const reader = await openReader(t, { at: 2 });
  await reader.togglePlay();
  const { length } = reader.drawn;
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 3, status: 'playing' });
  await reader.wait(PREPARING_SHOWN_AFTER_MS);
  assert.deepEqual(new Set(reader.drawn.slice(length)), new Set(['playing']));

  await reader.sentenceEnds();
  await reader.wait(PREPARING_SHOWN_AFTER_MS - 1);
  assert.deepEqual(place(reader), { at: 4, status: 'playing' });
  await reader.wait(1);
  assert.deepEqual(place(reader), { at: 4, status: 'preparing' });
  await reader.act(answer);
  assert.deepEqual([place(reader), reader.audio.paused], [{ at: 4, status: 'playing' }, false]);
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
  assert.equal(reader.now.secondsLeft, before / 2);
  await reader.wait(SPEED_SETTLES_MS);
  assert.deepEqual([reader.audio.playbackRate, reader.audio.loads], [2, PUTS_THE_REST_IN ? 2 : 1]);
  await reader.sentenceEnds();
  assert.equal(reader.audio.playbackRate, 2);
  assert.equal(server.audio.at(-1)?.rate, '2');
});

/** What can come in the moment before the voice follows, and which sentence is heard then. */
const BEFORE_THE_VOICE_FOLLOWS: Record<string, { does: (reader: Reader) => Promise<void>; plays: number }> = {
  'the sentence ends': { does: (reader) => reader.sentenceEnds(), plays: 2 },
  'another sentence is pressed': { does: (reader) => reader.pressSentence(7), plays: 7 },
  'a pause, and Play at once': { does: async (reader) => { await reader.togglePlay(); await reader.togglePlay(); }, plays: 1 },
  'a pause, and Play after a while': { does: async (reader) => { await reader.togglePlay(); await reader.wait(5000); await reader.togglePlay(); }, plays: 1 },
  'a note, and on': { does: async (reader) => { await reader.act((playback) => playback.wait()); await reader.wait(5000); await reader.act((playback) => playback.goOn()); }, plays: 1 },
};
for (const [name, { does, plays }] of Object.entries(BEFORE_THE_VOICE_FOLLOWS)) {
  test(`a change of the speed is never lost: ${name}`, async (t) => {
    const reader = await openReader(t, { at: 1 });
    await reader.togglePlay();
    await reader.act(() => { reader.audio.currentTime = 4; });
    await reader.act((playback) => playback.setSpeedPercent(150));
    await does(reader);
    const { loads } = reader.audio;
    assert.deepEqual([place(reader), await clipIn(reader.audio), reader.audio.playbackRate, reader.audio.paused], [{ at: plays, status: 'playing' }, `wav ${plays}`, 1.5, false]);
    await reader.wait(1000);
    assert.deepEqual([reader.audio.playbackRate, reader.audio.loads, heardUpTo(reader.audio)], [1.5, loads, plays === 1 ? 4 : 0], 'and heard once');
  });
}

test('a change of the speed is never lost: another book takes over', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.act((playback) => playback.setSpeedPercent(150));
  await reader.leave();
  const next = await openReader(t, { at: 3 });
  await next.togglePlay();
  await next.wait(1000);
  assert.deepEqual([next.audio.playbackRate, await clipIn(next.audio), next.audio.paused, next.audio.loads], [1.5, 'wav 3', false, 2]);
});

test('the speed is kept for the next book, in steps of 0.05', async (t) => {
  const reader = await openReader(t);
  await reader.act((playback) => playback.setSpeedPercent(115));
  assert.deepEqual([reader.audio.playbackRate, storage.getItem('lectrice.speed')], [1.15, '115']);
  await reader.leave();
  const nextBook = await renderHook(usePlayback, { document: bookAt(null), voiceId: 'heart', canPlay: true, sleepClock: createSleepClock(), ...NO_TROUBLE });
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
  const nextBook = await renderHook(usePlayback, { document: bookAt(null), voiceId: 'heart', canPlay: true, sleepClock: createSleepClock(), ...NO_TROUBLE });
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

const NOT_MADE = refused('SpeechSynthesisFailed', 2003, 'Speech generation failed.', 500);
/** These sentences can't be made; only the first `times` tries of each fail. */
const failing = (t: TestContext, sentenceIds: readonly number[], times = Infinity) => {
  t.mock.method(console, 'error', () => {});
  t.mock.method(console, 'warn', () => {});
  for (const sentenceId of sentenceIds) {
    server.failing.set(sentenceId, NOT_MADE);
    server.failuresLeft.set(sentenceId, times);
  }
};

test('a sentence that fails once is asked for again and read, and nobody is told', async (t) => {
  // The prefetch is a try, too.
  failing(t, [3], 2);
  const reader = await openReader(t, { at: 2 });
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), reader.now.failure, reader.leftOut, await clipIn(reader.audio)], [{ at: 3, status: 'playing' }, null, 0, 'wav 3']);
});

test('one that fails again is left out: the reading goes on with the next and says so', async (t) => {
  failing(t, [3]);
  const reader = await openReader(t, { at: 2 });
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), reader.now.failure, reader.leftOut, await clipIn(reader.audio), reader.audio.paused], [{ at: 4, status: 'playing' }, null, 1, 'wav 4', false]);
  assert.equal(askedFor().filter((id) => id === 3).length, 3, 'ahead, when its turn came, and once more');
});

test('the third in a row stops the voice there; Play begins to count anew', async (t) => {
  failing(t, [2, 3, 4]);
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), reader.now.failure, reader.leftOut], [{ at: 4, status: 'paused' }, { reason: 'voiceStopped', detail: 'Speech generation failed.' }, 2]);
  await reader.togglePlay();
  assert.deepEqual([place(reader), reader.now.failure, reader.leftOut], [{ at: 7, status: 'playing' }, null, 3]);
});

test('a sentence that is heard in between ends the row, one that only begins does not', async (t) => {
  failing(t, [2, 3, 7, 9]);
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sentenceEnds();
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), reader.leftOut], [{ at: 10, status: 'playing' }, 4]);

  // Each clip opens and breaks off in the middle.
  const breaks = () => reader.act(() => {
    reader.audio.readyState = 0;
    reader.audio.dispatchEvent(new Event('error'));
  });
  server.failing.clear();
  await reader.pressSentence(0);
  for (let failure = 0; failure < 6; failure += 1) await breaks();
  assert.deepEqual([place(reader), reader.now.failure?.reason], [{ at: 2, status: 'paused' }, 'voiceStopped']);
});

test('the last sentence of the book is left out: the book is finished', async (t) => {
  failing(t, [LAST]);
  const reader = await openReader(t, { at: 10 });
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), reader.leftOut], [{ at: LAST, status: 'ended' }, 1]);
});

test('the last sentence of a chapter is left out: "end of chapter" pauses there all the same', async (t) => {
  failing(t, [7]);
  const reader = await openReader(t, { at: 4 });
  await reader.togglePlay();
  await reader.sleepAfter('chapter');
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), ...sleeping(reader)], [{ at: 9, status: 'paused' }, 'off', null]);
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
  test(`a sentence that fails while the book is paused is nobody's business; ${name} asks for it again`, async (t) => {
    failing(t, [3]);
    const reader = await openReader(t, { at: 3 });
    assert.deepEqual([place(reader), reader.now.failure, reader.leftOut], [{ at: 3, status: 'paused' }, null, 0]);
    server.failing.clear();
    await press(reader);
    assert.deepEqual([place(reader), reader.now.failure, reader.audio.paused], [{ at: 3, status: 'playing' }, null, false]);
  });
}

test('Play while the audio is still being made waits for that one request', async (t) => {
  let answer = () => {};
  server.slow.set(3, new Promise((resolve) => { answer = resolve; }));
  const reader = await openReader(t, { at: 3 });
  await reader.togglePlay();
  assert.equal(reader.now.status, 'preparing');
  await reader.act(answer);
  assert.deepEqual([reader.now.status, reader.audio.loads, askedFor().filter((id) => id === 3).length], ['playing', 1, 1]);
});

test('a sound output that stops working is named, leaves nothing out, and Play tries it again', async (t) => {
  t.mock.method(console, 'error', () => {});
  const reader = await openReader(t, { at: 3 });
  await reader.togglePlay();
  await reader.act(() => { reader.audio.dispatchEvent(new Event('error')); });
  assert.deepEqual([place(reader), reader.now.failure?.reason, reader.leftOut], [{ at: 3, status: 'paused' }, 'noSound', 0]);
  for (const press of [() => reader.togglePlay(), async () => { await reader.pressSentence(3); await reader.togglePlay(); }]) {
    const { loads } = reader.audio;
    await press();
    assert.deepEqual([place(reader), reader.now.failure, reader.audio.loads], [{ at: 3, status: 'playing' }, null, loads + 1], 'the element that failed plays nothing more');
    await reader.act(() => { reader.audio.dispatchEvent(new Event('error')); });
  }
});

test('a sound that the browser cannot play is tried once more; its event and its refused play() are one failure', async (t) => {
  t.mock.method(console, 'error', () => {});
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  const { play } = audio;
  t.after(() => { audio.play = play; });
  await reader.togglePlay();
  let refuse = (_cause: unknown) => {};
  audio.play = () => new Promise((_, reject) => { refuse = reject; });
  const breaks = () => reader.act(() => {
    audio.readyState = 0;
    audio.dispatchEvent(new Event('error'));
    refuse(new DOMException('No source', 'NotSupportedError'));
  });
  await reader.sentenceEnds();
  await breaks();
  assert.deepEqual([place(reader).at, reader.leftOut], [2, 0]);
  await breaks();
  assert.deepEqual([place(reader).at, reader.leftOut, reader.now.failure], [3, 1, null]);
});

test('a voice that is gone is told to the engine and stops at once', async (t) => {
  t.mock.method(console, 'warn', () => {});
  t.mock.method(console, 'error', () => {});
  server.failing.set(1, refused('SpeechEngineUnavailable', 2002, "The speech engine isn't available.", 503));
  const reader = await openReader(t);
  await reader.togglePlay();
  await reader.sentenceEnds();
  assert.deepEqual([reader.engineFailures, reader.now.failure?.reason, place(reader), reader.leftOut], [1, 'noVoice', { at: 1, status: 'paused' }, 0]);
  await reader.change({ canPlay: false });
  assert.equal(reader.now.status, 'paused');
});

test("the system's media keys play, pause and step", async (t) => {
  const reader = await openReader(t);
  assert.deepEqual({ ...mediaSession.metadata }, { title: 'The Lamp and the Boat', artist: '1. The Lamp', album: 'Lectrice' });
  await reader.act(() => pressMediaKey('play'));
  assert.deepEqual([reader.now.status, mediaSession.playbackState], ['playing', 'playing']);
  await reader.act(() => pressMediaKey('nexttrack'));
  assert.deepEqual(place(reader), { at: 1, status: 'playing' });
  await reader.act(() => pressMediaKey('previoustrack'));
  await reader.act(() => pressMediaKey('pause'));
  assert.deepEqual(place(reader), { at: 0, status: 'paused' });
});

const sleeping = (reader: Awaited<ReturnType<typeof openReader>>) => [reader.now.sleep.choice, reader.now.sleep.minutesLeft];

test('every request says which pauses are set and how long this player needs between two clips', async (t) => {
  await openReader(t, { at: 1 });
  assert.deepEqual(server.audio.map(({ pauses, gap }) => [pauses, gap]), [['natural', GAP], ['natural', GAP], ['natural', GAP]]);
});

test('other pauses in the middle of a sentence: it is read to its end, and the clips that wait are asked for again', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  reader.audio.currentTime = 4;
  server.audio = [];
  await reader.act(() => pausesSetting.set('long'));
  assert.deepEqual([place(reader), reader.audio.loads, reader.audio.paused, heardUpTo(reader.audio)], [{ at: 1, status: 'playing' }, 1, false, 4]);
  assert.deepEqual(server.audio.map(({ sentenceId, pauses }) => [sentenceId, pauses]), [[2, 'long'], [3, 'long']]);
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), server.audio.at(-1)], [{ at: 2, status: 'playing' }, { sentenceId: 4, voice: 'heart', rate: '1', code: 'false', footnotes: 'false', pauses: 'long', gap: GAP }]);
});

test('other pauses while nothing was heard yet: the clip at hand is asked for again, too', async (t) => {
  const reader = await openReader(t, { at: 1 });
  server.audio = [];
  await reader.act(() => pausesSetting.set('short'));
  assert.deepEqual(server.audio.map(({ sentenceId, pauses }) => [sentenceId, pauses]), [[1, 'short'], [2, 'short'], [3, 'short']]);
  await reader.togglePlay();
  await reader.act(() => {});
  assert.deepEqual([place(reader), reader.audio.loads, askedFor()], [{ at: 1, status: 'playing' }, 1, [1, 2, 3]]);
});

test('a switch of what is read aloud asks again for the clips that wait, since another sentence may follow them', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  server.audio = [];
  await reader.act((playback) => playback.setReadAloud({ skippedBlocks: false, footnotes: true }));
  assert.deepEqual([server.audio.map(({ sentenceId, footnotes }) => [sentenceId, footnotes]), reader.audio.loads], [[[2, 'true'], [3, 'true']], 1]);
});

test('the time left follows the pauses at once, and Play after a change of them is no return to the book', async (t) => {
  const reader = await openReader(t, { at: 1 });
  const left: number[] = [];
  for (const pauses of ['short', 'natural', 'long'] as const) {
    await reader.act(() => pausesSetting.set(pauses));
    left.push(reader.now.secondsLeft);
    assert.equal(left.at(-1), secondsLeft(reader.now.order, 1, { pauses, rate: 1 }));
  }
  assert.ok(left[0] < left[1] && left[1] < left[2], left.join(' < '));
  await reader.togglePlay();
  await reader.togglePlay();
  await reader.wait(10 * MINUTE_MS);
  await reader.act(() => pausesSetting.set('short'));
  await reader.togglePlay();
  assert.equal(reader.now.currentSentenceId, 1);
});

for (const speedPercent of [100, 200]) {
  test(`the fade ends with the last word and not in the pause after it, at ${speedPercent} %`, async (t) => {
    speedSetting.set(speedPercent);
    server.pauseHeader = '1000';
    const reader = await openReader(t, { at: 1 });
    await reader.togglePlay();
    await reader.sleepAfter(15);
    await reader.wait(15 * MINUTE_MS);
    const volumeAt = async (currentTime: number) => {
      reader.audio.currentTime = currentTime;
      await reader.wait(CLOCK_STEP_MS);
      return reader.audio.volume;
    };
    // Ten seconds, of which the last one is the pause. The three seconds of the fade are three of the clock.
    const span = 3 * (speedPercent / 100);
    assert.equal(await volumeAt(9 - span), 1);
    assert.equal(await volumeAt(9 - span / 2), 0.5);
    assert.equal(await volumeAt(9), 0);
    assert.equal(await volumeAt(9.6), 0);
    await reader.sentenceEnds();
    assert.deepEqual([place(reader), reader.audio.volume], [{ at: 2, status: 'paused' }, 1]);
  });
}

test('a time that is up in the pause after a sentence makes it the last one', async (t) => {
  server.pauseHeader = '1000';
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  // Two and a half seconds of the clip are left, and one and a half of its words.
  reader.audio.currentTime = 7.5;
  await reader.wait(15 * MINUTE_MS - 3000);
  assert.equal(reader.now.sleep.minutesLeft, 1);
  reader.audio.currentTime = 8.25;
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(reader.audio.volume, 1, 'the time is not up before the clip ends');
  reader.audio.currentTime = 7.5;
  await reader.wait(1000);
  reader.audio.currentTime = 8.25;
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(reader.audio.volume, 0.5);
});

for (const header of [null, '', 'soon', '-300', 'Infinity']) {
  test(`an answer that says nothing useful about its pause (${header}) has none`, async (t) => {
    server.pauseHeader = header;
    const reader = await openReader(t, { at: 1 });
    await reader.togglePlay();
    await reader.sleepAfter(15);
    await reader.wait(15 * MINUTE_MS);
    reader.audio.currentTime = 8.5;
    await reader.wait(CLOCK_STEP_MS);
    assert.equal(reader.audio.volume, 0.5);
  });
}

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

test('the volume that is set is heard at once, in every clip, and in the next book', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.act(() => volumeSetting.set(40));
  await reader.togglePlay();
  assert.equal(reader.audio.volume, 0.4);
  await reader.sentenceEnds();
  await reader.act(() => volumeSetting.set(5));
  assert.deepEqual([reader.audio.volume, reader.audio.loads, reader.now.status], [0.05, 2, 'playing']);
  await reader.leave();
  const next = await openReader(t, { at: 3 });
  await next.togglePlay();
  assert.deepEqual([next.audio.volume, storage.getItem('lectrice.volume')], [0.05, '5']);
});

test('a fade begins and ends at the volume that is set, also when that is changed in the middle of it', async (t) => {
  volumeSetting.set(60);
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(15);
  await reader.wait(15 * MINUTE_MS);
  assert.equal(reader.audio.volume, 0.6);
  reader.audio.currentTime = 8.5;
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(reader.audio.volume, 0.3);
  await reader.act(() => volumeSetting.set(20));
  assert.equal(reader.audio.volume, 0.1, 'the fade goes on from there');
  await reader.sentenceEnds();
  assert.deepEqual([reader.now.status, reader.audio.volume], ['paused', 0.2]);
  await reader.togglePlay();
  assert.deepEqual([reader.now.status, reader.audio.volume], ['playing', 0.2]);
});

test('a fade that is broken off leaves the volume that is set: a jump, a pause, a longer time, a book that is left', async (t) => {
  volumeSetting.set(60);
  const inFade = async () => {
    const reader = await openReader(t, { at: 1 });
    await reader.togglePlay();
    await reader.sleepAfter(15);
    await reader.wait(15 * MINUTE_MS);
    reader.audio.currentTime = 8.5;
    await reader.wait(CLOCK_STEP_MS);
    assert.equal(reader.audio.volume, 0.3);
    return reader;
  };
  type InFade = Awaited<ReturnType<typeof inFade>>;
  const ways: Record<string, (reader: InFade) => Promise<void>> = {
    'a jump': (reader) => reader.pressSentence(10),
    'a pause': (reader) => reader.togglePlay(),
    'a longer time': (reader) => reader.sleepAfter(30),
    'the book is left': (reader) => reader.leave(),
    'a voice sample or a note': (reader) => reader.act((playback) => playback.wait()),
  };
  for (const [name, way] of Object.entries(ways)) {
    const reader = await inFade();
    await way(reader);
    assert.equal(reader.audio.volume, 0.6, name);
    await reader.leave();
  }
});

test('another speed in the middle of the fade: it goes on, and is not loud in between', async (t) => {
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  await reader.togglePlay();
  await reader.sleepAfter(15);
  // The time is up in this sentence, but not yet.
  await reader.wait(15 * MINUTE_MS - 1000);
  audio.currentTime = 8.5;
  await reader.wait(CLOCK_STEP_MS);
  assert.equal(audio.volume, 0.5);
  audio.opensByHand = true;
  const volumes: number[] = [];
  const listens = () => volumes.push(audio.volume);
  await reader.act((playback) => playback.setSpeedPercent(110));
  listens();
  await reader.wait(2 * CLOCK_STEP_MS);
  // Told by the browser when the new clip takes the speed over.
  await reader.act(() => { audio.dispatchEvent(new Event('ratechange')); });
  listens();
  await reader.wait(CLOCK_STEP_MS);
  listens();
  await reader.act(() => audio.open());
  listens();
  await reader.wait(CLOCK_STEP_MS);
  listens();
  assert.ok(volumes.every((volume) => volume <= 0.5), String(volumes));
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

test('the shortest and the longest time: one minute and three hours', async (t) => {
  const reader = await openReader(t, { at: 1 });
  await reader.togglePlay();
  await reader.sleepAfter(1);
  await reader.wait(MINUTE_MS - 11_000);
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 2, status: 'playing' }, [1, 1]]);
  await reader.wait(11_000);
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 3, status: 'paused' }, ['off', null]]);
  await reader.togglePlay();
  await reader.sleepAfter(180);
  reader.waitHidden(180 * MINUTE_MS - 11_000);
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 4, status: 'playing' }, [180, 1]]);
  reader.waitHidden(11_000);
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 7, status: 'paused' }, ['off', null]]);
});

test('−, + and "+15 min" go on from the minutes that are shown, and the last sentence plays on at once', async (t) => {
  const reader = await openReader(t, { at: 1 });
  const press = (button: SleepPress) => reader.act(({ sleep }) => sleep.choose(sleepAfterPress(sleep.minutesLeft, button)));
  await reader.togglePlay();
  await reader.sleepAfter(30);
  await reader.wait(2.5 * MINUTE_MS);
  assert.deepEqual(sleeping(reader), [30, 28]);
  await press('add');
  assert.deepEqual(sleeping(reader), [43, 43]);
  await press('more');
  await press('more');
  assert.deepEqual(sleeping(reader), [50, 50]);
  for (let presses = 0; presses < 9; presses += 1) await press('less');
  assert.deepEqual(sleeping(reader), [5, 5]);
  await reader.wait(5 * MINUTE_MS);
  assert.deepEqual(sleeping(reader), [5, 0]);
  await press('more');
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), sleeping(reader)], [{ at: 2, status: 'playing' }, [5, 5]]);
  await press('less');
  assert.deepEqual(sleeping(reader), ['off', null]);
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

test('a book that ends before the time turns the timer off; one that is left before hands it on to the next', async (t) => {
  const sleepClock = createSleepClock();
  const before = await openReader(t, { at: 1, sleepClock });
  await before.togglePlay();
  await before.sleepAfter(60);
  await before.wait(20 * MINUTE_MS);
  await before.leave();
  const reader = await openReader(t, { at: LAST, sleepClock });
  assert.deepEqual(sleeping(reader), [60, 40]);
  await reader.togglePlay();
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
  assert.deepEqual([place(reader), reader.audio.loads], [{ at: 3, status: 'playing' }, PUTS_THE_REST_IN ? 2 : 1]);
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
      write: () => reader.act((playback) => playback.wait()),
      step: reader.next,
      jump: () => reader.pressSentence(10),
      speed: () => reader.act((playback) => playback.setSpeedPercent(150)),
    };
    await events.write();
    assert.equal(reader.now.status, 'paused');
    reader.audio.currentTime = 4;
    for (const event of meanwhile) await events[event]();
    await reader.act((playback) => playback.goOn());
    assert.equal(reader.now.status === 'preparing' ? 'playing' : reader.now.status, expected);
    if (expected === 'playing' && before === 'playing') assert.deepEqual([reader.now.currentSentenceId, heardUpTo(reader.audio)], [2, 4], 'in the middle of the sentence');
  });
}

test('the sleep timer stands still while a note is written, and the step back after a long note is the usual one', async (t) => {
  const reader = await openReader(t, { at: 3 });
  await reader.sleepAfter(15);
  await reader.togglePlay();
  await reader.wait(MINUTE_MS);
  await reader.act((playback) => playback.wait());
  await reader.wait(6 * MINUTE_MS);
  assert.equal(reader.now.sleep.minutesLeft, 14);
  await reader.act((playback) => playback.goOn());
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
  'a note is written': { does: (reader) => reader.act((playback) => playback.wait()), plays: null },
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
  'a note': { does: async (reader) => { await reader.togglePlay(); await hearsHalf(reader); await reader.act((playback) => playback.wait()); }, plays: 1, fromItsStart: false },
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
    assert.deepEqual([audio.waits, audio.loads - loads], fromItsStart || PUTS_THE_REST_IN ? [[0], 1] : [[], 0]);
    assert.equal(heardUpTo(audio), fromItsStart ? 0 : HALF_SECONDS, 'it goes on where it was');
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
  await reader.wait(PREPARING_SHOWN_AFTER_MS - 1);
  assert.equal(reader.now.status, 'paused');
  await reader.wait(1);
  assert.equal(reader.now.status, 'playing');
  await reader.togglePlay();
  assert.deepEqual([reader.now.status, audio.paused], ['paused', true], 'and a second press pauses');
  await reader.act(() => audio.open());
});

/** Where GStreamer 1.20 leaves the position now and then, in seconds before the end, and how long it has to stand there until the clip counts as over. */
const LOST_ENDS = [
  { left: 0, standsMs: 200, what: 'at its end' },
  { left: 0.065, standsMs: 200, what: 'in the quiet that every clip ends with' },
  { left: 0.1, standsMs: 1000, what: 'a little earlier, where a word may still be heard' },
  { left: 0.45, standsMs: 1000, what: 'in its last half second' },
];
/** So much later the player may notice it: the clock of these tests goes on in steps of 100 ms. */
const LOOKS_MS = 200;

for (const { left, standsMs, what } of LOST_ENDS) {
  test(`a clip that stands ${what} is over, although the browser does not say so`, async (t) => {
    const warned = t.mock.method(console, 'warn', () => {});
    const reader = await openReader(t, { at: 1 });
    const { audio } = reader;
    await reader.togglePlay();
    // The player looks rarely before the last half second.
    audio.currentTime = audio.duration - 0.52;
    await reader.wait(1100);
    audio.currentTime = audio.duration - left;
    audio.stands = true;
    await reader.wait(standsMs - 10);
    assert.deepEqual(place(reader), { at: 1, status: 'playing' }, 'the browser has a moment to say it');
    await reader.wait(10 + LOOKS_MS);
    assert.deepEqual([place(reader), audio.paused, await clipIn(audio), warned.mock.callCount()], [{ at: 2, status: 'playing' }, false, 'wav 2', 1]);
  });
}

test('a clip is not over while its position moves, nor where it stands far from its end or has not begun', async (t) => {
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  await reader.togglePlay();
  for (let left = 0.5; left > 0.01; left -= 0.01) {
    audio.currentTime = audio.duration - left;
    await reader.wait(150);
  }
  assert.deepEqual(place(reader), { at: 1, status: 'playing' }, 'it is slow');
  const { loads } = audio;
  audio.stands = true;
  audio.currentTime = audio.duration - 0.6;
  await reader.wait(2900);
  assert.deepEqual([place(reader), audio.loads], [{ at: 1, status: 'playing' }, loads], 'far from its end');
  audio.duration = 0.3;
  audio.currentTime = 0;
  await reader.wait(2900);
  assert.deepEqual([place(reader), audio.loads], [{ at: 1, status: 'playing' }, loads], 'a short one that is slow to begin');
});

/** In the middle of a sentence the player looks once a second. */
const NOTICED_AFTER_MS = 3000 + 1000 + CLOCK_STEP_MS;
/** Second by second, so that a clip that is put in meanwhile is opened. */
const waitSeconds = async (reader: Reader, ms: number) => { for (let left = ms; left > 0; left -= 1000) await reader.wait(Math.min(1000, left)); };

test('a clip whose sound stops by itself in the middle goes on anew from there, and nobody is told', async (t) => {
  const warned = t.mock.method(console, 'warn', () => {});
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  await reader.togglePlay();
  audio.currentTime = 4;
  audio.stands = true;
  await reader.wait(2900);
  assert.equal(audio.loads, 1, 'it may only be late');
  await reader.wait(NOTICED_AFTER_MS - 2900);
  audio.stands = false;
  assert.deepEqual([place(reader), audio.paused, await clipIn(audio), audio.loads, warned.mock.callCount()], [{ at: 1, status: 'playing' }, false, 'wav 1', 2, 1]);
  assert.equal(heardUpTo(audio), 4);
  await waitSeconds(reader, 20_000);
  assert.equal(audio.loads, 2, 'it sounds again');
  await reader.sentenceEnds();
  assert.deepEqual([place(reader), audio.loads], [{ at: 2, status: 'playing' }, 3]);
});

test('a clip that never begins to sound is started anew, too', async (t) => {
  t.mock.method(console, 'warn', () => {});
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  audio.soundsAtOnce = false;
  await reader.togglePlay();
  await reader.wait(NOTICED_AFTER_MS);
  assert.deepEqual([place(reader), audio.loads], [{ at: 1, status: 'playing' }, 2]);
});

test('a sound that stops again and again is said after three new starts; Play begins to count anew', async (t) => {
  t.mock.method(console, 'warn', () => {});
  t.mock.method(console, 'error', () => {});
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  audio.stands = true;
  await reader.togglePlay();
  await waitSeconds(reader, 11_000);
  assert.deepEqual([place(reader), audio.loads, reader.now.failure], [{ at: 1, status: 'playing' }, 4, null]);
  await waitSeconds(reader, 2000);
  assert.deepEqual([place(reader), audio.loads, reader.now.failure?.reason], [{ at: 1, status: 'paused' }, 4, 'noSound']);
  await waitSeconds(reader, 60_000);
  assert.equal(audio.loads, 4);
  await reader.togglePlay();
  await waitSeconds(reader, NOTICED_AFTER_MS);
  assert.deepEqual([place(reader), audio.loads, reader.now.failure], [{ at: 1, status: 'playing' }, 6, null]);
});

/** All that looks like a sound that has stopped, for a minute. */
const ONLY_LOOKS_STOPPED: Record<string, (reader: Reader) => Promise<void>> = {
  'it is paused': async (reader) => { await reader.togglePlay(); await waitSeconds(reader, MINUTE_MS); },
  'a note makes it wait': async (reader) => { await reader.act((playback) => playback.wait()); await waitSeconds(reader, MINUTE_MS); },
  'the clip is being opened': async (reader) => { reader.audio.opensByHand = true; await reader.sentenceEnds(); await waitSeconds(reader, MINUTE_MS); },
  'the next sentence is being made': async (reader) => { server.slow.set(4, new Promise(() => {})); await reader.pressSentence(4); await waitSeconds(reader, MINUTE_MS); },
  'the computer slept': (reader) => Promise.resolve(reader.waitHidden(MINUTE_MS)),
};
for (const [name, does] of Object.entries(ONLY_LOOKS_STOPPED)) {
  test(`nothing is started anew: ${name}`, async (t) => {
    const warned = t.mock.method(console, 'warn', () => {});
    const reader = await openReader(t, { at: 1 });
    await reader.togglePlay();
    await reader.act(() => { reader.audio.currentTime = 4; });
    reader.audio.stands = true;
    await reader.wait(1000);
    await does(reader);
    await reader.wait(1000);
    assert.equal(warned.mock.callCount(), 0);
    await reader.act(() => reader.audio.open());
  });
}

test('a clip that stands at its end is not over while it is paused, and is after the next Play', async (t) => {
  t.mock.method(console, 'warn', () => {});
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  await reader.togglePlay();
  audio.currentTime = audio.duration - 0.065;
  audio.stands = true;
  await reader.togglePlay();
  await reader.wait(20_000);
  assert.deepEqual(place(reader), { at: 1, status: 'paused' });
  await reader.togglePlay();
  await reader.wait(200 + LOOKS_MS);
  assert.deepEqual(place(reader), { at: 2, status: 'playing' });
});

test('a clip is over once, whoever says it first and however late the next one comes', async (t) => {
  t.mock.method(console, 'warn', () => {});
  let answer = () => {};
  server.slow.set(2, new Promise((resolve) => { answer = resolve; }));
  const reader = await openReader(t, { at: 1 });
  const { audio } = reader;
  await reader.togglePlay();
  audio.currentTime = audio.duration;
  audio.stands = true;
  await reader.wait(1000 + LOOKS_MS);
  await reader.wait(PREPARING_SHOWN_AFTER_MS);
  assert.deepEqual(place(reader), { at: 2, status: 'preparing' }, 'the player noticed it');
  await reader.sentenceEnds();
  assert.deepEqual(place(reader), { at: 2, status: 'preparing' }, 'the browser says it, too');
  audio.opensByHand = true;
  await reader.act(answer);
  assert.equal(await clipIn(audio), 'wav 2');
  await reader.sentenceEnds();
  assert.equal(reader.now.currentSentenceId, 2, 'even while the next clip is being opened');
  await reader.act(() => audio.open());
  audio.opensByHand = false;
  audio.currentTime = audio.duration;
  await reader.sentenceEnds();
  assert.equal(reader.now.currentSentenceId, 3);
  const { position } = reader.now;
  await reader.sentenceEnds();
  await reader.sentenceEnds();
  assert.equal(reader.now.position, position + 2, 'each clip has its own end');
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
  await third.wait(PREPARING_SHOWN_AFTER_MS);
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
  assert.deepEqual([reader.now.failure, place(reader), await clipIn(audio)], [null, { at: 4, status: 'playing' }, 'wav 4']);
  await reader.previous();
  await reader.act(() => audio.open());
  assert.deepEqual([place(reader), await clipIn(audio)], [{ at: 3, status: 'playing' }, 'wav 3'], 'going back asks for it again');
});
