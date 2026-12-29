import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SHORTCUTS, isSingleSign, shortcutFor } from '../src/config/shortcuts.ts';
import type { KeyPress } from '../src/config/shortcuts.ts';
import type { CleanDocument, TocEntry } from '../src/types/document.ts';
import { moveTarget } from '../src/utils/moves.ts';
import { buildPlaybackOrder } from '../src/utils/playbackOrder.ts';
import { TEXT_ONLY } from '../src/utils/readAloud.ts';
import { chapterStep } from '../src/utils/toc.ts';

/** "Ctrl+Shift+f" as the browser tells it. */
const press = (keys: string, repeat = false): KeyPress => {
  const parts = keys === '+' ? ['+'] : keys.split(/\+(?!$)/);
  return { key: parts.at(-1) ?? '', ctrlKey: parts.includes('Ctrl'), altKey: parts.includes('Alt'), shiftKey: parts.includes('Shift'), metaKey: parts.includes('Meta'), repeat };
};

test('every key does what the list says', () => {
  const expected: [string, string | null][] = [
    [' ', 'togglePlay'], ['ArrowLeft', 'previousSentence'], ['ArrowRight', 'nextSentence'],
    ['Shift+ArrowLeft', 'previousParagraph'], ['Shift+ArrowRight', 'nextParagraph'],
    ['Ctrl+ArrowLeft', 'previousChapter'], ['Ctrl+ArrowRight', 'nextChapter'], ['Alt+ArrowLeft', 'goBack'],
    ['s', 'slower'], ['F', 'faster'], ['Shift+S', 'slower'], ['b', 'bookmark'], ['c', 'toggleChapters'], ['Shift+?', 'showKeys'], ['?', 'showKeys'],
    ['Ctrl+f', 'find'], ['Meta+f', 'find'], ['Ctrl++', 'largerText'], ['Ctrl+Shift++', 'largerText'], ['Ctrl+=', 'largerText'], ['Ctrl+-', 'smallerText'], ['Ctrl+0', 'usualText'], ['Ctrl+,', 'openSettings'], ['Ctrl+o', 'openPdf'],
    ['Enter', 'nextFound'], ['Shift+Enter', 'previousFound'],
    // Not ours.
    ['Ctrl+Enter', null], ['Alt+Enter', null],
    ['Ctrl+c', null], ['Ctrl+b', null], ['Ctrl+s', null], ['Alt+f', null], ['Ctrl+Shift+f', null], ['Ctrl+Shift+ArrowLeft', null], ['Alt+Shift+ArrowLeft', null], ['Shift+ ', null], ['Alt+ArrowRight', null], ['+', null], ['0', null], [',', null], ['x', null], ['ArrowUp', null], ['Escape', null],
  ];
  for (const [keys, action] of expected) assert.equal(shortcutFor(press(keys), true), action, keys);
});

test('with the switch off, single letters and signs do nothing and the rest works', () => {
  assert.deepEqual(SHORTCUTS.filter(isSingleSign).flatMap(({ keys }) => keys.map(({ key }) => key)).sort(), ['?', 'b', 'c', 'f', 's']);
  for (const keys of ['s', 'f', 'b', 'c', '?', 'Shift+B']) assert.equal(shortcutFor(press(keys), false), null, keys);
  for (const keys of [' ', 'ArrowLeft', 'Shift+ArrowLeft', 'Ctrl+f', 'Alt+ArrowLeft', 'Ctrl+,']) assert.notEqual(shortcutFor(press(keys), false), null, keys);
});

test('holding a key goes on for moves and speed, and switches nothing on and off', () => {
  for (const keys of ['ArrowRight', 'Shift+ArrowRight', 'Ctrl+ArrowRight', 's', 'f', 'Ctrl++', 'Enter', 'Shift+Enter']) assert.notEqual(shortcutFor(press(keys, true), true), null, keys);
  for (const keys of [' ', 'b', 'c', 'Ctrl+f', '?', 'Ctrl+,', 'Alt+ArrowLeft']) assert.equal(shortcutFor(press(keys, true), true), null, keys);
});

/** 0 · 1 2 3 · (footnote 4) · 5 6 */
const book = {
  blocks: [
    { id: 0, kind: 'heading', level: 1, pageIndex: 1, sentences: [{ id: 0, text: 'a', pageIndex: 1 }] },
    { id: 1, kind: 'paragraph', pageIndex: 1, sentences: [1, 2, 3].map((id) => ({ id, text: 'a', pageIndex: 1 })) },
    { id: 2, kind: 'footnote', spoken: false, pageIndex: 1, sentences: [{ id: 4, text: 'a', pageIndex: 1 }] },
    { id: 3, kind: 'paragraph', pageIndex: 1, sentences: [5, 6].map((id) => ({ id, text: 'a', pageIndex: 1 })) },
  ],
} as unknown as CleanDocument;

test('paragraph steps: back first goes to the start of this one, and what is not read is passed over', () => {
  const order = buildPlaybackOrder(book, TEXT_ONLY);
  const step = (from: number, by: number) => moveTarget(order, from, { kind: 'step', by, unit: 'paragraph' });
  assert.deepEqual([step(2, 1), step(3, 1), step(5, 1), step(6, 1)], [5, 5, null, null]);
  assert.deepEqual([step(3, -1), step(1, -1), step(0, -1), step(5, -1), step(6, -1)], [1, 0, null, 1, 5]);
});

const entry = (id: number, level: TocEntry['level'], title: string, sentenceId: number): TocEntry => ({ id, level, title, sentenceId, pageIndex: 1 });
const toc = [entry(0, 1, 'Preface', 10), entry(1, 1, 'Part I', 20), entry(2, 2, 'Chapter 1 Lamps', 22), entry(3, 3, 'Wicks', 30), entry(4, 2, 'Chapter 2 Boats', 40), entry(5, 1, 'Part II', 50), entry(6, 2, 'Chapter 3 Tides', 52)];

test('chapter keys: sections are passed over, parts are not lost, back first goes to the start of this chapter', () => {
  const step = (from: number, direction: 1 | -1) => chapterStep(toc, from, direction, (start) => start === from);
  assert.deepEqual([step(5, 1), step(12, 1), step(20, 1), step(23, 1), step(31, 1), step(45, 1), step(50, 1), step(60, 1)], [10, 20, 22, 40, 40, 50, 52, null]);
  assert.deepEqual([step(60, -1), step(52, -1), step(50, -1), step(40, -1), step(31, -1), step(22, -1), step(12, -1), step(10, -1), step(5, -1)], [52, 50, 40, 22, 22, 20, 10, null, null]);
  assert.equal(chapterStep([], 5, 1, () => false), null);
});
