import { storage } from './harness/browser.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { createStoredSetting } from '../src/hooks/storedSetting.ts';
import { parseReadAloud } from '../src/utils/readAloud.ts';
import { MAX_SPEED_PERCENT, MIN_SPEED_PERCENT, SPEED_SHORTCUTS, SPEED_STEP_PERCENT, DEFAULT_SPEED_PERCENT, fasterSpeed, formatSpeed, parseSpeedPercent, slowerSpeed, speedRate, toSpeedStep } from '../src/utils/speed.ts';
import { DEFAULT_TEXT_SIZE, TEXT_SIZES, isLargestText, isSmallestText, largerText, parseTextSize, smallerText, textSizeCss, textSizeName, toTextSize } from '../src/utils/textSize.ts';
import { THEME_STORAGE_KEY, parseTheme, shownTheme } from '../src/utils/theme.ts';

interface SpeedCase { percent: number; becomes: number; }
interface SpeedGrid {
  min: number; max: number; step: number; default: number; shortcuts: number[];
  toGrid: SpeedCase[]; slower: SpeedCase[]; faster: SpeedCase[];
  labels: { percent: number; label: string }[];
  stored: { text: string | null; becomes: number }[];
}
const grid = JSON.parse(readFileSync(new URL('../../shared-cases/speed-grid.json', import.meta.url), 'utf8')) as SpeedGrid;

test('the speed grid: the cases every app shares', () => {
  assert.deepEqual([MIN_SPEED_PERCENT, MAX_SPEED_PERCENT, SPEED_STEP_PERCENT, DEFAULT_SPEED_PERCENT, SPEED_SHORTCUTS], [grid.min, grid.max, grid.step, grid.default, grid.shortcuts]);
  for (const { percent, becomes } of grid.toGrid) assert.equal(toSpeedStep(percent), becomes, `${percent}`);
  for (const { percent, becomes } of grid.slower) assert.equal(slowerSpeed(percent), becomes, `slower than ${percent}`);
  for (const { percent, becomes } of grid.faster) assert.equal(fasterSpeed(percent), becomes, `faster than ${percent}`);
  for (const { percent, label } of grid.labels) assert.equal(formatSpeed(percent), label);
  for (const { text, becomes } of grid.stored) assert.equal(parseSpeedPercent(text), becomes, `stored ${text}`);
});

test('all 26 speeds are reached by pressing "faster", and none shows a long number', () => {
  const speeds = [MIN_SPEED_PERCENT];
  while (speeds.at(-1) !== MAX_SPEED_PERCENT) speeds.push(fasterSpeed(speeds.at(-1) ?? 0));
  assert.equal(speeds.length, 26);
  for (const percent of speeds) {
    assert.match(formatSpeed(percent), /^[0-2](\.\d{1,2})?×$/);
    assert.equal(slowerSpeed(fasterSpeed(percent)), percent === MAX_SPEED_PERCENT ? percent - SPEED_STEP_PERCENT : percent);
    assert.equal(Math.round(speedRate(percent) * 100), percent);
  }
});

test('text sizes: seven steps, the largest twice the default, and any stored value lands on one', () => {
  assert.equal(TEXT_SIZES.length, 7);
  assert.equal(TEXT_SIZES.at(-1)?.px, 2 * DEFAULT_TEXT_SIZE);
  assert.deepEqual([smallerText(19), largerText(19), smallerText(15), largerText(38)], [17, 22, 15, 38]);
  assert.deepEqual([isSmallestText(15), isSmallestText(17), isLargestText(38), isLargestText(32)], [true, false, true, false]);
  assert.deepEqual([toTextSize(20), toTextSize(29), toTextSize(1), toTextSize(500)], [19, 32, 15, 38]);
  assert.deepEqual([null, '26', '27', '', 'big', '-5', '19.5', '0', '99999'].map(parseTextSize), [19, 26, 26, 19, 19, 19, 19, 19, 19]);
  assert.deepEqual([textSizeName(19), textSizeCss(19)], ['Large', '1.1875rem']);
});

test('theme: an unknown one follows the system', () => {
  assert.deepEqual([null, 'dark', 'light', 'system', 'black', ''].map(parseTheme), ['system', 'dark', 'light', 'system', 'system', 'system']);
  assert.deepEqual([shownTheme('system', true), shownTheme('system', false), shownTheme('dark', false), shownTheme('light', true)], ['dark', 'light', 'dark', 'light']);
});

test('the script in the head shows the same theme as the app, also with storage blocked', () => {
  const script = readFileSync(new URL('../public/theme.js', import.meta.url), 'utf8');
  const run = (getItem: (key: string) => string | null, systemIsDark: boolean) => {
    const page = { shown: '', meta: { content: '' } };
    runInNewContext(script, {
      localStorage: { getItem },
      matchMedia: () => ({ matches: systemIsDark }),
      document: { documentElement: { setAttribute: (_: string, value: string) => { page.shown = value; } }, querySelector: () => page.meta },
    });
    assert.equal(page.meta.content, page.shown);
    return page.shown;
  };
  for (const systemIsDark of [true, false]) {
    for (const stored of [null, 'system', 'light', 'dark', 'black', '']) {
      assert.equal(run((key) => (key === THEME_STORAGE_KEY ? stored : 'wrong key'), systemIsDark), shownTheme(parseTheme(stored), systemIsDark), `${stored}, system dark ${systemIsDark}`);
    }
    assert.equal(run(() => { throw new Error('blocked'); }, systemIsDark), shownTheme('system', systemIsDark));
  }
});

test('what an older version stored is kept: the voice as it is, and the switches', () => {
  storage.clear();
  storage.setItem('lectrice.voice', 'bf_emma');
  storage.setItem('lectrice.readAloud', '{"skippedBlocks":true,"footnotes":false}');
  const voice = createStoredSetting<string | null>('lectrice.voice', (stored) => stored || null);
  const readAloud = createStoredSetting('lectrice.readAloud', parseReadAloud, JSON.stringify);
  assert.deepEqual([voice.get(), readAloud.get()], ['bf_emma', { skippedBlocks: true, footnotes: false }]);
  assert.equal(readAloud.get(), readAloud.get(), 'one object, or React would draw for ever');
  let changes = 0;
  readAloud.subscribe(() => { changes += 1; });
  readAloud.set({ skippedBlocks: true, footnotes: false });
  assert.equal(changes, 0, 'the same switches are no change');
  readAloud.set({ skippedBlocks: true, footnotes: true });
  assert.deepEqual([changes, storage.getItem('lectrice.readAloud')], [1, '{"skippedBlocks":true,"footnotes":true}']);
});

test('a stored setting tells its listeners once per change and is there after a restart', () => {
  storage.clear();
  const setting = createStoredSetting('lectrice.speed', parseSpeedPercent);
  const heard: number[] = [];
  const stop = setting.subscribe(() => heard.push(setting.get()));
  setting.set(110);
  setting.set(110);
  stop();
  setting.set(120);
  assert.deepEqual(heard, [110]);
  assert.equal(createStoredSetting('lectrice.speed', parseSpeedPercent).get(), 120);
});
