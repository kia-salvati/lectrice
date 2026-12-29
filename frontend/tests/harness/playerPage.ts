/** The player of the app with invented books: what the app shows of it, a server that can be slow or refuse, and voice samples beside it. */
import { FakeAudio, openDialogs, sessionValues, storage } from './browser.ts';
import type { TestContext } from 'node:test';
import { Fragment, createElement, useLayoutEffect } from 'react';
import { openApp, render } from './hooks.ts';
import { json, nothing, refused, serve } from './server.ts';
import type { Playback } from '../../src/hooks/usePlayback.ts';
import type { PauseStyle } from '../../src/utils/timeLeft.ts';
import type { SmallPlayer } from '../../src/utils/smallPlayer.ts';
import type { VoiceSample } from '../../src/player/useVoiceSample.ts';
import type { OpenedDocument } from '../../src/types/document.ts';

export const bookOf = (id: string, more: Partial<OpenedDocument> = {}, words = 'Sentence'): OpenedDocument => ({
  id, title: `The ${id}`, sourceFileName: `${id}.pdf`, pageCount: 1, cleanerVersion: 1, pages: [], toc: [],
  blocks: [{ id: 0, kind: 'paragraph', pageIndex: 1, sentences: Array.from({ length: 60 }, (_, at) => ({ id: at, text: `${words} ${at} of the ${id}.`, pageIndex: 1 })) }],
  lastSentenceId: 10, listenedAt: null, ...more,
});

type Answer = ReturnType<typeof json>;

export const createServer = () => {
  const server = {
    told: [] as string[],
    engine: 'ready',
    voices: ['heart', 'bella'],
    texts: new Map<string, OpenedDocument>(),
    /** Where the server has each book, once a place was saved. */
    places: new Map<string, number>(),
    /** Answers that take their time: "open kite", "audio kite 11", "voices", "sample heart". */
    holds: new Map<string, Promise<void>>(),
    /** Refused so many times. */
    refusals: new Map<string, { answer: Answer; times: number }>(),
  };
  const answer = async (method: string, url: URL, body: string): Promise<Answer | typeof nothing> => {
    if (url.pathname.startsWith('/api/requests/')) return nothing;
    const come = async (what: string, good: () => Answer | typeof nothing): Promise<Answer | typeof nothing> => {
      server.told.push(what);
      await server.holds.get(what);
      const refusal = server.refusals.get(what);
      if (refusal && refusal.times > 0) {
        refusal.times -= 1;
        return refusal.answer;
      }
      return good();
    };
    if (url.pathname === '/api/health') return come('health', () => json({ status: 'ok', speechEngine: server.engine }));
    const isLost = server.engine === 'failed' && (url.pathname.startsWith('/api/voices') || url.pathname.endsWith('/audio'));
    if (isLost) return refused('SpeechEngineUnavailable', 2002, 'No voice.', 503);
    if (url.pathname === '/api/voices') return come('voices', () => json({ voices: server.voices.map((id) => ({ id, name: id, language: 'en-US', gender: 'female' })), defaultVoiceId: server.voices[0] }));
    const sample = /^\/api\/voices\/(\w+)\/sample$/.exec(url.pathname)?.[1];
    if (sample) return come(`sample ${sample}`, () => ({ status: 200, body: `sample ${sample}` }) as Answer);
    const [, id, rest = ''] = /^\/api\/documents\/(\w+)\/?(.*)$/.exec(url.pathname) ?? [];
    if (rest === '') return come(`open ${id}`, () => {
      const book = server.texts.get(id) ?? bookOf(id);
      return json({ ...book, lastSentenceId: server.places.get(id) ?? book.lastSentenceId });
    });
    if (rest === 'summary') return json({ id, title: `The ${id}`, isOutdated: false });
    if (rest === 'position') {
      const { sentenceId } = JSON.parse(body) as { sentenceId: number };
      return come(`saved ${id} ${sentenceId}`, () => {
        server.places.set(id, sentenceId);
        return nothing;
      });
    }
    if (rest === 'read-ahead') return nothing;
    const sentenceId = /^sentences\/(\d+)\/audio$/.exec(rest)?.[1];
    if (sentenceId) return come(`audio ${id} ${sentenceId}`, () => ({ status: 200, body: `${id} ${sentenceId}` }) as Answer);
    throw new Error(`${method} ${url.pathname}`);
  };
  serve(({ method, url, init }) => answer(method, url, String(init.body)));
  return server;
};

/** An answer that comes when `release` is called. */
export const hold = () => {
  let release = () => {};
  const held = new Promise<void>((resolve) => { release = resolve; });
  return { held, release };
};

export interface Screen { book: string | null; isWriting: boolean; samples: number; engineVersion: string; loadAgain: (() => Promise<void>) | null; }

/** What the window keeps for a page that is loaded again. */
const WINDOW_KEYS = ['lectrice.heardBook', 'lectrice.goingsOn'];

/** With a `hash` it is the page after a reload: what the window kept is still there. */
export const openPlayerPage = async (t: TestContext, hash = '', { isInShell = true } = {}) => {
  storage.clear();
  openDialogs.length = 0;
  if (hash === '') WINDOW_KEYS.forEach((key) => sessionValues.removeItem(key));
  window.location.hash = hash;
  const app = await openApp();
  const load = <Module>(path: string) => app.load<Module>(path);
  const store = await load<typeof import('../../src/player/playerStore.ts')>('/src/player/playerStore.ts');
  const { HeardBook } = await load<typeof import('../../src/player/HeardBook.tsx')>('/src/player/HeardBook.tsx');
  const { useSpeech } = await load<typeof import('../../src/player/useSpeech.ts')>('/src/player/useSpeech.ts');
  const { useReadingWaits } = await load<typeof import('../../src/player/useReadingWaits.ts')>('/src/player/useReadingWaits.ts');
  const { useBookOnScreen } = await load<typeof import('../../src/player/useBookOnScreen.ts')>('/src/player/useBookOnScreen.ts');
  const { useSmallPlayer } = await load<typeof import('../../src/player/useSmallPlayer.ts')>('/src/player/useSmallPlayer.ts');
  const { useVoiceSample } = await load<typeof import('../../src/player/useVoiceSample.ts')>('/src/player/useVoiceSample.ts');
  const { startBook } = await load<typeof import('../../src/player/startBook.ts')>('/src/player/startBook.ts');
  const { bringBackHeardBook, readBookAgain } = await load<typeof import('../../src/player/bringBackHeardBook.ts')>('/src/player/bringBackHeardBook.ts');

  const seen = { heard: null as string | null, /** Another playback has another one. */ key: null as number | null, playback: null as Playback | null, message: null as string | null, waiting: null as string | null, small: null as SmallPlayer | null, shown: null as OpenedDocument | null, samples: [] as VoiceSample[] };
  const BookPage = ({ id, isWriting }: { id: string; isWriting: boolean }) => {
    useBookOnScreen(id);
    useReadingWaits(isWriting);
    return null;
  };
  const Samples = ({ at }: { at: number }) => {
    const sample = useVoiceSample();
    useLayoutEffect(() => {
      seen.samples[at] = sample;
      return () => { delete seen.samples[at]; };
    });
    return null;
  };
  const Pill = () => {
    const heard = store.usePlayer((player) => player.heard?.document.id ?? null);
    const key = store.usePlayer((player) => player.heard?.key ?? null);
    const playback = store.usePlayer((player) => player.playback);
    const message = store.usePlayer((player) => player.message?.kind ?? null);
    const waiting = store.usePlayer((player) => player.waiting?.document.id ?? null);
    const small = useSmallPlayer({ isLibrary: true });
    const shown = store.usePlayer((player) => player.shown);
    useLayoutEffect(() => { Object.assign(seen, { heard, key, playback, message, waiting, small, shown }); });
    return null;
  };
  const App = ({ book, isWriting, samples, engineVersion, loadAgain }: Screen) => {
    const speech = useSpeech(engineVersion, loadAgain);
    return createElement(Fragment, null,
      createElement(HeardBook, { speech }),
      book !== null && createElement(BookPage, { key: book, id: book, isWriting }),
      Array.from({ length: samples }, (_, at) => createElement(Samples, { key: at, at })),
      createElement(Pill));
  };

  bringBackHeardBook({ isInShell });
  let screen: Screen = { book: /^#\/read\/(\w+)$/.exec(hash)?.[1] ?? null, isWriting: false, samples: 0, engineVersion: 'fast', loadAgain: null };
  const drawn = await render(App, screen);
  const change = (next: Partial<Screen>) => {
    screen = { ...screen, ...next };
    if ('book' in next) window.dispatchEvent(new Event('hashchange'));
    return drawn.rerender(screen);
  };
  let isGone = false;
  const leave = async () => {
    if (isGone) return;
    isGone = true;
    await drawn.unmount();
    await app.close();
  };
  t.after(leave);
  /** Its process ends: nothing that the page would still do on its way out counts. */
  const die = async () => {
    const kept = WINDOW_KEYS.map((key) => [key, sessionValues.getItem(key)] as const);
    await leave();
    for (const [key, value] of kept) if (value !== null) sessionValues.setItem(key, value);
  };
  return {
    seen, store, startBook, readBookAgain, load, change,
    act: drawn.after,
    die,
    pause: (ms: number) => drawn.after(() => {}).then(() => new Promise((resolve) => { setTimeout(resolve, ms); })).then(() => drawn.after(() => {})),
    now: () => [seen.heard, seen.playback?.status, seen.playback?.currentSentenceId],
    small: () => seen.small,
    /** The element that was made last: the one that reads books, or that of the samples once there was one. */
    audio: () => FakeAudio.current,
    hear: (sample: number, voiceId: string, pauses?: PauseStyle) => drawn.after(() => seen.samples[sample].toggle(voiceId, pauses)),
  };
};

export const quiet = (t: TestContext) => {
  t.mock.method(console, 'error', () => {});
  t.mock.method(console, 'warn', () => {});
};
export { refused };

export type Page = Awaited<ReturnType<typeof openPlayerPage>>;
