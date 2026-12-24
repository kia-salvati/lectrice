import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { BACK_OFFER_MS, FAR_JUMP_SENTENCES, NO_JUMPS, SETTLE_MS, SETTLE_SENTENCES, afterPlaceChange, settle } from '../src/utils/jumpHistory.ts';
import type { PlaceChange } from '../src/utils/jumpHistory.ts';
import { LONG_PAUSE_MS, SHORT_SENTENCE_CHARS, stepsBack } from '../src/utils/stepBack.ts';

const shared = <Cases>(name: string): Cases => JSON.parse(readFileSync(new URL(`../../shared-cases/${name}.json`, import.meta.url), 'utf8')) as Cases;

interface JumpCases {
  farJump: number; settleSentences: number; settleMs: number; offerMs: number;
  cases: { name: string; start: number; events: { jump?: number; step?: number; play?: number; hear?: number; back?: true }[]; at: number; backTo: number | null; offers: boolean }[];
}

test('back after a jump: the cases every app shares', () => {
  const { farJump, settleSentences, settleMs, offerMs, cases } = shared<JumpCases>('jump-history');
  assert.deepEqual([FAR_JUMP_SENTENCES, SETTLE_SENTENCES, SETTLE_MS, BACK_OFFER_MS], [farJump, settleSentences, settleMs, offerMs]);
  for (const { name, start, events, ...expected } of cases) {
    let at = start;
    let history = NO_JUMPS;
    let heardMs = 0;
    let offers = false;
    const go = (kind: PlaceChange['kind'], to: number) => {
      const before = history.arrival;
      history = afterPlaceChange(history, { kind, from: at, to }, (place) => place);
      at = to;
      offers = history.arrival !== before;
      if (offers) heardMs = 0;
    };
    for (const event of events) {
      offers = false;
      if (event.jump !== undefined) go('jump', event.jump);
      if (event.step !== undefined) go('step', at + event.step);
      for (let played = 0; played < (event.play ?? 0); played += 1) go('heard', at + 1);
      if (event.back && history.backTo !== null) go('back', history.backTo);
      heardMs += event.hear ?? 0;
      if (heardMs >= SETTLE_MS) history = settle(history);
    }
    assert.deepEqual({ at, backTo: history.backTo, offers }, expected, name);
  }
});

interface StepBackCases {
  pauseMs: number; shortSentence: number;
  cases: { name: string; pausedMs: number | null; before: number[]; partStarts: number[]; steps: number }[];
}

test('the step back after a long pause: the cases every app shares', () => {
  const { pauseMs, shortSentence, cases } = shared<StepBackCases>('step-back');
  assert.deepEqual([LONG_PAUSE_MS, SHORT_SENTENCE_CHARS], [pauseMs, shortSentence]);
  for (const { name, pausedMs, before, partStarts, steps } of cases) {
    assert.equal(stepsBack({ pausedMs, charsBefore: (at) => before[at - 1] ?? null, isPartStart: (at) => partStarts.includes(at) }), steps, name);
  }
});
