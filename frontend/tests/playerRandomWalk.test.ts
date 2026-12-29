import { FakeAudio } from './harness/browser.ts';
import { test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { bookOf, createServer, hold, openPlayerPage, quiet, refused } from './harness/playerPage.ts';

/**
 * Random things done with three books, two lists of voices and an open note, beside a small model of the rules (spec §1.2, §1.3, §1.6): which
 * book is heard, whether it plays, what waits. Every walk is told by its number: `FROM=812 SEEDS=1 node --test tests/playerRandomWalk.test.ts`.
 */
const FROM = Number(process.env.FROM ?? 1);
const SEEDS = Number(process.env.SEEDS ?? 4);
const TURNS = 250;
/** Longer ones let more places be saved in between. */
const REST_MS = Number(process.env.REST ?? 20);
/** The last place has arrived by then. */
const SAVED_AFTER_MS = 1500;

const BOOKS = ['kite', 'lamp', 'boat'];
const LAST = 59;

interface Model {
  shown: string | null;
  heard: string | null;
  /** `waiting`: for the note or the sample; it goes on by itself. */
  is: 'paused' | 'playing' | 'waiting' | 'ended';
  played: Set<string>;
  isWriting: boolean;
  sample: { list: number; voiceId: string } | null;
  /** ▶ was pressed at it, and its text is on its way. */
  coming: { id: string; arrives: () => void } | null;
  /** "… waits · Go back to it" */
  left: { id: string; plays: boolean; isFinished: boolean } | null;
  isVoiceLost: boolean;
}

const randomOf = (seed: number) => {
  let last = seed * 7919;
  return () => {
    last = (last * 1103515245 + 12345) & 0x7fffffff;
    return last / 0x7fffffff;
  };
};

const walk = async (t: TestContext, seed: number) => {
  quiet(t);
  const random = randomOf(seed);
  const oneOf = <Item,>(items: readonly Item[]): Item => items[Math.floor(random() * items.length)];
  const server = createServer();
  const page = await openPlayerPage(t);
  const { store } = page;
  const settings = await page.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');
  const corrections = await page.load<typeof import('../src/hooks/corrections.ts')>('/src/hooks/corrections.ts');

  const model: Model = { shown: 'kite', heard: 'kite', is: 'paused', played: new Set(), isWriting: false, sample: null, coming: null, left: null, isVoiceLost: false };
  let doesLoadingWork = true;
  await page.change({ loadAgain: async () => { if (doesLoadingWork) server.engine = 'ready'; } });
  await page.change({ book: 'kite' });
  const book = page.audio();
  await page.change({ samples: 2 });
  const samples = page.audio();
  let version = 0;
  /** Where each book was heard or moved last. One that has only begun somewhere, without a sound, is still where it was. */
  const places = new Map<string, number>();
  let begun = { key: page.seen.key, place: 10, counts: false };
  /** The book begins at a sentence that was pressed. */
  let isPlaceChosen = false;
  const placeNow = () => page.seen.playback?.currentSentenceId ?? 0;

  /** Somebody wants to hear the book in the player. A voice that was lost is loaded for it, if that works. */
  const plays = () => {
    if (model.heard !== null) model.played.add(model.heard);
    model.sample = null;
    if (model.isVoiceLost) {
      doesLoadingWork = random() < 0.6;
      model.isVoiceLost = !doesLoadingWork;
    }
    if (!model.isVoiceLost) model.is = 'playing';
    else if (model.is !== 'ended') model.is = 'paused';
  };
  const waits = () => {
    if (model.is === 'playing') model.is = 'waiting';
  };
  /** Nobody has the voice loaded for this. */
  const goesOn = () => {
    if (model.is === 'waiting' && !model.isWriting && model.sample === null) model.is = model.isVoiceLost ? 'paused' : 'playing';
  };
  const moves = () => {
    if (model.is !== 'playing') model.is = 'paused';
  };
  const takesOver = (id: string) => {
    const { heard, is, played } = model;
    const isInUse = is === 'playing' || is === 'waiting';
    const left = heard !== null && (isInUse || played.has(heard)) ? { id: heard, plays: isInUse, isFinished: is === 'ended' } : null;
    Object.assign(model, { heard: id, is: 'paused', left });
  };
  const noteEnds = () => {
    model.isWriting = false;
    goesOn();
  };
  /** Its text may still come after that, and nobody wants it any more. */
  const givesUpComing = () => {
    const { coming } = model;
    model.coming = null;
    return () => page.act(() => coming?.arrives());
  };

  /** Each does it to the model and to the page. Null: it can't be done now. */
  const actions: Record<string, () => Promise<unknown> | null> = {
    'the library': () => {
      model.shown = null;
      noteEnds();
      return page.change({ book: null, isWriting: false });
    },
    'a book is opened': () => {
      const id = oneOf(BOOKS);
      if (id === model.shown || id === model.coming?.id) return null;
      model.shown = id;
      noteEnds();
      if ((model.is === 'paused' || model.is === 'ended') && model.heard !== id) {
        Object.assign(model, { heard: id, is: 'paused' });
        if (model.left?.id === id) model.left = null;
      }
      return page.change({ book: id, isWriting: false });
    },
    'Play or pause': () => {
      if (model.heard === null || !(model.played.has(model.heard) || model.shown === model.heard)) return page.act(() => assert.equal(store.togglePlay(), false));
      if (model.is === 'playing') {
        model.is = 'paused';
        return page.act(() => { store.togglePlay(); });
      }
      const late = givesUpComing();
      plays();
      return page.act(() => { oneOf([() => store.togglePlay(), () => page.seen.playback?.play()])(); }).then(late);
    },
    'a note begins or ends': () => {
      if (model.shown === null) return null;
      if (model.isWriting) noteEnds();
      else {
        model.isWriting = true;
        waits();
      }
      return page.change({ isWriting: model.isWriting });
    },
    'a voice is pressed': () => {
      if (model.isVoiceLost) return null;
      const next = { list: oneOf([0, 1]), voiceId: oneOf(['heart', 'bella']) };
      if (model.sample?.list === next.list && model.sample.voiceId === next.voiceId) {
        model.sample = null;
        goesOn();
      } else {
        model.sample = next;
        waits();
      }
      return page.hear(next.list, next.voiceId);
    },
    'a sample ends': () => {
      if (model.sample === null) return null;
      model.sample = null;
      goesOn();
      return page.act(() => { samples.dispatchEvent(new Event('ended')); });
    },
    'a sentence ends': () => {
      if (model.is !== 'playing') return null;
      if (placeNow() === LAST) model.is = 'ended';
      return page.act(() => { book.dispatchEvent(new Event('ended')); });
    },
    'a jump to the last sentence': () => {
      if (model.heard === null) return null;
      moves();
      return page.act(() => page.seen.playback?.moveTo({ kind: 'jump', sentenceId: LAST }));
    },
    'a step': () => {
      const by = oneOf([1, -1] as const);
      if (model.heard === null || placeNow() + by < 0 || placeNow() + by > LAST) return null;
      moves();
      return page.act(() => store.step(by));
    },
    'quick steps': () => {
      if (model.heard === null || placeNow() < 2 || placeNow() > LAST - 2) return null;
      moves();
      return page.act(() => { [1, 1, -1].forEach((by) => store.step(by as 1 | -1)); });
    },
    '"Listen to …"': () => {
      const { shown } = page.seen;
      if (model.shown === null || shown?.id !== model.shown || model.heard === model.shown) return null;
      const late = givesUpComing();
      const sentenceId = oneOf([null, 20, 30]);
      isPlaceChosen = sentenceId !== null;
      takesOver(model.shown);
      plays();
      return page.act(() => { store.listenTo(shown, sentenceId); }).then(late);
    },
    '"Go back to it"': () => {
      // The message goes after ten seconds.
      if (model.left === null || page.seen.waiting === null) return null;
      const { id, plays: playsAgain, isFinished } = model.left;
      const late = givesUpComing();
      Object.assign(model, { heard: id, is: isFinished ? 'ended' : 'paused', left: null });
      if (playsAgain) plays();
      return page.act(() => store.goBackToWaiting()).then(late);
    },
    '▶ in the library': () => {
      const id = oneOf(BOOKS);
      const isFinished = random() < 0.3;
      if (id === model.heard) {
        if (model.is === 'playing') return null;
        const late = givesUpComing();
        if (isFinished) model.is = 'paused';
        plays();
        return page.act(() => page.startBook({ documentId: id, isFinished })).then(late);
      }
      const { held, release } = hold();
      const late = givesUpComing();
      server.holds.set(`open ${id}`, held);
      model.coming = { id, arrives: () => {
        server.holds.delete(`open ${id}`);
        release();
      } };
      return page.act(() => page.startBook({ documentId: id, isFinished })).then(late);
    },
    'its text arrives': () => {
      if (model.coming === null) return null;
      const { id, arrives } = model.coming;
      model.coming = null;
      takesOver(id);
      if (model.isWriting) {
        model.is = 'waiting';
        model.played.add(id);
      } else plays();
      return page.act(arrives);
    },
    'a book is removed': () => {
      const id = oneOf(BOOKS);
      if (id === model.shown) return null;
      const late = model.coming?.id === id ? givesUpComing() : () => Promise.resolve();
      if (model.heard === id) Object.assign(model, { heard: null, is: 'paused' });
      if (model.left?.id === id) model.left = null;
      model.played.delete(id);
      return page.act(() => { void store.stopHearing(id); }).then(late);
    },
    'its PDF again': () => {
      const id = oneOf(BOOKS);
      if (id === model.coming?.id) return null;
      const before = store.heardDocument(id)?.blocks;
      return page.act(() => page.readBookAgain(id)).then(() => assert.ok(store.heardDocument(id)?.blocks === before, 'its text is another object'));
    },
    'its text was made again': () => {
      const id = oneOf(BOOKS);
      if (id === model.coming?.id) return null;
      server.texts.set(id, bookOf(id, { lastSentenceId: 25 }, `Words ${version += 1}`));
      server.places.set(id, 25);
      places.set(id, 25);
      return page.act(() => page.readBookAgain(id));
    },
    'some sentences fail': () => page.act(() => {
      for (let sentence = 0; sentence < LAST; sentence += 7) server.refusals.set(`audio ${model.heard} ${sentence}`, { answer: refused('SpeechSynthesisFailed', 2003, 'No.', 500), times: oneOf([1, 2]) });
    }),
    'another voice model': () => (model.isVoiceLost ? null : page.change({ engineVersion: `model ${version += 1}` })),
    'the voice is lost': () => {
      if (model.isVoiceLost || model.sample !== null) return null;
      model.isVoiceLost = true;
      server.engine = 'failed';
      if (model.is === 'playing') model.is = 'paused';
      return page.change({ engineVersion: `lost ${version += 1}` });
    },
    'another voice': () => page.act(() => settings.voiceSetting.set(oneOf(['heart', 'bella']))),
    'other pauses': () => page.act(() => settings.pausesSetting.set(oneOf(['short', 'natural', 'long']))),
    'other words': () => page.act(() => corrections.correctionsRestored()),
    'another speed': () => page.act(() => settings.speedSetting.set(oneOf([100, 150, 200]))),
    'read aloud or not': () => page.act(() => settings.readAloudSetting.set({ skippedBlocks: random() < 0.5, footnotes: random() < 0.5 })),
    'another name': () => page.act(() => store.renameBook(oneOf(BOOKS), `Name ${version += 1}`)),
    'a moment': () => page.pause(REST_MS),
  };

  const small = () => {
    const { heard, shown, is, played } = model;
    if (heard === null || heard === shown || !played.has(heard)) return null;
    if (page.seen.playback?.failure) return 'stopped';
    return is === 'ended' ? 'finished' : is;
  };
  const done: string[] = [];
  const names = Object.keys(actions);
  for (let turn = 0; turn < TURNS; turn += 1) {
    const name = oneOf(names);
    const before = { heard: page.seen.heard, place: placeNow() };
    const doing = actions[name]();
    if (doing === null) continue;
    done.push(name);
    await doing;
    await page.act(() => {});
    const { heard, playback, samples: lists, waiting } = page.seen;
    const trail = `turn ${turn}, after: ${done.slice(-12).join(' → ')}. Expected ${JSON.stringify({ ...model, played: [...model.played], coming: model.coming?.id })}`;
    assert.equal(heard, model.heard, trail);
    assert.deepEqual([playback?.isWanted ?? false, playback?.isWaiting() ?? false, playback?.status === 'ended'], ['playing', 'waiting', 'ended'].map((is) => model.is === is), trail);
    assert.deepEqual([!book.paused, !samples.paused], [model.is === 'playing', model.sample !== null], `who speaks, ${trail}`);
    assert.deepEqual([0, 1].map((list) => lists[list].heard?.voiceId ?? null), [0, 1].map((list) => (model.sample?.list === list ? model.sample.voiceId : null)), trail);
    assert.equal(page.small()?.state ?? null, small(), `the small player, ${trail}`);
    if (waiting !== null) assert.equal(waiting, model.left?.id, `who waits, ${trail}`);
    if (page.seen.key !== begun.key) begun = { key: page.seen.key, place: heard === before.heard ? before.place : placeNow(), counts: false };
    begun.counts ||= isPlaceChosen || model.is === 'playing' || placeNow() !== begun.place;
    isPlaceChosen = false;
    if (heard !== null && begun.counts) places.set(heard, placeNow());
  }
  assert.deepEqual([book.touchedWhileOpening, samples.touchedWhileOpening], [0, 0], 'a clip that was being opened was left alone');
  assert.equal(FakeAudio.current, samples, 'there is one element for books and one for samples');
  // The place of a sentence that has just begun is saved with the next one, or now.
  await page.act(() => { void page.seen.playback?.stop(); });
  const saved = () => [...places.keys()].map((id) => [id, server.places.get(id) ?? bookOf(id).lastSentenceId]);
  const until = performance.now() + SAVED_AFTER_MS;
  while (String(saved()) !== String([...places]) && performance.now() < until) await page.pause(REST_MS);
  assert.deepEqual(saved(), [...places], 'the places on the server');
};

for (let seed = FROM; seed < FROM + SEEDS; seed += 1) test(`a random walk through the app (${seed}): one voice at a time, and only who may stops it`, (t) => walk(t, seed));
