import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildPlaybackOrder } from '../src/utils/playbackOrder.ts';
import { CHARS_PER_SECOND, QUIET_IN_CLIPS_MS, QUIET_MS, countChars, lengthLeft, secondsToHear } from '../src/utils/timeLeft.ts';
import type { PauseKind, PauseStyle } from '../src/utils/timeLeft.ts';
import type { Block, CleanDocument, SpokenLength } from '../src/types/document.ts';

const shared = <Cases>(name: string) => JSON.parse(readFileSync(new URL(`../../shared-cases/${name}`, import.meta.url), 'utf8')) as Cases;

interface PauseCase { name: string; readSkipped: boolean; readFootnotes: boolean; blocks: { kind: Block['kind']; sentences: string }[]; after: [number, PauseKind | null][]; }
const pauses = shared<{ inTheClips: { after: number; before: number }; quietMs: typeof QUIET_MS; cases: PauseCase[] }>('pauses.json');
interface TimeCase { name: string; length: SpokenLength; pauses: PauseStyle; speedPercent: number; seconds: number; }
const times = shared<{ charsPerSecond: typeof CHARS_PER_SECOND; cases: TimeCase[] }>('time-left.json');

test('the numbers are those of the core', () => {
  assert.deepEqual(QUIET_MS, pauses.quietMs);
  assert.equal(QUIET_IN_CLIPS_MS, pauses.inTheClips.after + pauses.inTheClips.before);
  assert.deepEqual(CHARS_PER_SECOND, times.charsPerSecond);
});

/** Every sentence has one letter, so the length from one to the next is that letter and the pause between them. */
const bookOf = (blocks: PauseCase['blocks']): CleanDocument => {
  let id = 0;
  const sentence = (sign: string) => ({ id: id++, text: 'a', pageIndex: 1, ...(sign === '-' ? { speechText: '' } : {}) });
  const built = blocks.map(({ kind, sentences }, at) => {
    const own = [...sentences].map(sentence);
    return { id: at, kind, pageIndex: 1, sentences: own, ...(kind === 'code' || kind === 'table' ? { cue: sentence('s') } : {}) };
  });
  return { blocks: built } as unknown as CleanDocument;
};
const BREAKS = [['sentence', 'sentenceBreaks'], ['paragraph', 'paragraphBreaks'], ['title', 'titleBreaks']] as const;

for (const { name, readSkipped, readFootnotes, blocks, after } of pauses.cases) {
  test(`pauses: ${name}`, () => {
    const order = buildPlaybackOrder(bookOf(blocks), { skippedBlocks: readSkipped, footnotes: readFootnotes });
    const found = order.sentenceIds.map((id, at) => [id, BREAKS.find(([, breaks]) => order.lengthFrom[at][breaks] > order.lengthFrom[at + 1][breaks])?.[0] ?? null]);
    assert.deepEqual(found, after);
    assert.deepEqual(order.lengthFrom.map(({ chars }) => chars), Array.from({ length: after.length + 1 }, (_, at) => after.length - at));
  });
}

for (const { name, length, pauses: style, speedPercent, seconds } of times.cases) {
  test(`time left: ${name}`, () => assert.ok(Math.abs(secondsToHear(length, { pauses: style, rate: speedPercent / 100 }) - seconds) <= 0.01));
}

test('characters are counted as the core counts them', () => {
  assert.deepEqual(['lamp', 'café', '🕯🕯 lit', ''].map(countChars), [4, 4, 6, 0]);
});

test('what is left counts what is read', () => {
  const part = (chars: number): SpokenLength => ({ chars, sentenceBreaks: 1, paragraphBreaks: 2, titleBreaks: 3 });
  const reading = { isFinished: false, left: { text: part(1000), cues: part(10), skipped: part(200), footnotes: part(50) } };
  assert.deepEqual(lengthLeft(reading, { skippedBlocks: false, footnotes: false }), { chars: 1010, sentenceBreaks: 2, paragraphBreaks: 4, titleBreaks: 6 });
  assert.equal(lengthLeft(reading, { skippedBlocks: true, footnotes: false }).chars, 1200);
  assert.equal(lengthLeft(reading, { skippedBlocks: true, footnotes: true }).chars, 1250);
});
