import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { MAX_SLEEP_MINUTES, SLEEP_FADE_MS, SLEEP_MINUTES, fadeVolume, sleepAfterPress, sleepInOtherBook, sleepMsLeft, stopsAfterSentence, toMinutesLeft } from '../src/utils/sleepTimer.ts';
import type { SleepChoice, SleepPress } from '../src/utils/sleepTimer.ts';
import { playerMessageText } from '../src/utils/playerMessageText.ts';
import { endOfChapterText, sleepAnnouncement, sleepMinutesText, sleepNoteText, sleepPart, sleepValueText } from '../src/utils/sleepText.ts';

interface SharedCases {
  minutes: number[];
  fadeMs: number;
  cases: { name: string; choice: SleepChoice; playedMs: number; next: number | null; chapterEnd: number | null; minutesLeft: number | null; sentenceLeft?: number; stopsHere: boolean }[];
  books: { name: string; choice: SleepChoice; playedMs: number; hasChapters: boolean; after: SleepChoice; says: string | null; minutesLeft: number | null }[];
  maxMinutes: number;
  presses: { name: string; minutesLeft: number | null; press: SleepPress; after: SleepChoice }[];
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

test('the sleep timer in another book: the cases every app shares', () => {
  for (const { name, choice, playedMs, hasChapters, after, says, minutesLeft } of shared.books) {
    const next = sleepInOtherBook(choice, hasChapters);
    const msLeft = sleepMsLeft(next, playedMs);
    assert.deepEqual([next, msLeft === null ? null : toMinutesLeft(msLeft)], [after, minutesLeft], name);
    assert.equal(says, next === choice ? null : playerMessageText('sleepOffNoChapters'), name);
  }
});

test('−, + and "+15 min": the cases every app shares', () => {
  assert.equal(MAX_SLEEP_MINUTES, shared.maxMinutes);
  for (const { name, minutesLeft, press, after } of shared.presses) assert.equal(sleepAfterPress(minutesLeft, press), after, name);
});

test('the sleep timer in words', () => {
  assert.deepEqual([sleepMinutesText(30), sleepMinutesText(60)], ['30 minutes', '1 hour']);
  assert.deepEqual([endOfChapterText({ number: '7', name: 'Long Documents' }), endOfChapterText({ number: null, name: 'Preface' }), endOfChapterText(null)], ['End of chapter 7', 'End of “Preface”', 'End of chapter']);
  const timer = { choice: 30, minutesLeft: 28, stopsAt: '23:41', chapter: { number: '7', name: 'Long Documents' } };
  assert.deepEqual([sleepValueText(timer), sleepValueText({ choice: 30, minutesLeft: 0 }), sleepValueText({ choice: 'chapter', minutesLeft: null })], ['28 min', '< 1 min', 'Chapter']);
  assert.deepEqual([sleepNoteText(timer, true), sleepNoteText(timer, false), sleepNoteText({ ...timer, minutesLeft: 0 }, true), sleepNoteText({ ...timer, choice: 'chapter' }, true), sleepNoteText({ ...timer, choice: 'off' }, true)],
    ['Stops at 23:41', 'Counts while a book is read', 'Stops after this sentence', 'Stops at the end of chapter 7', undefined]);
  assert.deepEqual([sleepAnnouncement(35), sleepAnnouncement('off')], ['Sleep timer: 35 minutes', 'Sleep timer: off']);
  assert.deepEqual([sleepPart('off', null), sleepPart(30, 28)?.text, sleepPart('chapter', null)?.text, sleepPart(15, 0)?.text], [null, '28 min', '', '']);
});
