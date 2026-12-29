import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { shortTitle } from '../src/utils/shortTitle.ts';

const { cases } = JSON.parse(readFileSync(new URL('../../shared-cases/short-title.json', import.meta.url), 'utf8')) as { cases: { name: string; title: string; max: number; short: string }[] };

for (const { name, title, max, short } of cases) test(`a short title: ${name}`, () => assert.equal(shortTitle(title, max), short));

test('a name of 200 signs without a space is cut, on the computer at 40', () => assert.equal(shortTitle('a'.repeat(200)), `${'a'.repeat(39)}…`));

test('a colon between two digits divides nothing, any other one does', () => {
  assert.equal(shortTitle('Murder on the 10:30 Train to the Green Hills', 28), 'Murder on the 10:30 Train…');
  assert.equal(shortTitle('Meet Me at 10:30: A Story of Trains and Hills', 28), 'Meet Me at 10:30');
  assert.equal(shortTitle('Summer of 2024: A Diary Full of Rain and Hills', 28), 'Summer of 2024');
  assert.equal(shortTitle('Good Numbers:7 Ways to Count the Green Hills', 28), 'Good Numbers');
});
