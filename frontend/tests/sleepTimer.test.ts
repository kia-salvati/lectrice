import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { SLEEP_FADE_MS, SLEEP_MINUTES, fadeVolume, sleepMsLeft, stopsAfterSentence, toMinutesLeft } from '../src/utils/sleepTimer.ts';
import type { SleepChoice } from '../src/utils/sleepTimer.ts';
import { endOfChapterText, sleepLineText, sleepMinutesText, sleepPart } from '../src/utils/sleepText.ts';

interface SharedCases {
  minutes: number[];
  fadeMs: number;
  cases: { name: string; choice: SleepChoice; playedMs: number; next: number | null; chapterEnd: number | null; minutesLeft: number | null; sentenceLeft?: number; stopsHere: boolean }[];
  fade: { name: string; leftMs: number; spanMs: number; volume: number }[];
}
const shared = JSON.parse(readFileSync(new URL('../../shared-cases/sleep-timer.json', import.meta.url), 'utf8')) as SharedCases;

test('the sleep timer: the cases every app shares', () => {
  assert.deepEqual([SLEEP_MINUTES, SLEEP_FADE_MS], [shared.minutes, shared.fadeMs]);
  for (const { name, choice, playedMs, next, chapterEnd, minutesLeft, sentenceLeft = 0, stopsHere } of shared.cases) {
    const msLeft = sleepMsLeft(choice, playedMs);
    assert.equal(msLeft === null ? null : toMinutesLeft(msLeft), minutesLeft, name);
    assert.equal(stopsAfterSentence({ choice, playedMs, sentenceMsLeft: sentenceLeft, nextSentenceId: next, chapterEndSentenceId: chapterEnd }), stopsHere, name);
  }
  for (const { name, leftMs, spanMs, volume } of shared.fade) assert.equal(fadeVolume(leftMs, spanMs), volume, name);
});

test('the sleep timer in words', () => {
  assert.deepEqual([sleepMinutesText(30), sleepMinutesText(60)], ['30 minutes', '1 hour']);
  assert.deepEqual([endOfChapterText({ number: '7', name: 'Long Documents' }), endOfChapterText({ number: null, name: 'Preface' }), endOfChapterText(null)], ['End of chapter 7', 'End of “Preface”', 'End of chapter']);
  assert.deepEqual([sleepLineText({ minutesLeft: 28, stopsAt: '23:41' }, true), sleepLineText({ minutesLeft: 28, stopsAt: '23:41' }, false), sleepLineText({ minutesLeft: 0, stopsAt: '23:41' }, true)], ['Stops at 23:41', '28 min left', 'Stops after this sentence']);
  assert.deepEqual([sleepPart('off', null), sleepPart(30, 28)?.text, sleepPart('chapter', null)?.text, sleepPart(15, 0)?.text], [null, '28 min', '', '']);
});
