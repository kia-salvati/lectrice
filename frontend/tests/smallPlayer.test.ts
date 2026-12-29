import { test } from 'node:test';
import assert from 'node:assert/strict';
import { hasSmallPlayer, smallPlayer } from '../src/utils/smallPlayer.ts';
import type { HeardBookFacts, SmallPlayerButton, SmallPlayerState } from '../src/utils/smallPlayer.ts';

const heard: HeardBookFacts = { title: 'The Long Book', pageLabel: '265', status: 'playing', isWaiting: false, hasFailed: false };
const elsewhere = { isLibrary: false };

const CASES: [name: string, facts: Partial<HeardBookFacts>, state: SmallPlayerState, words: string, buttons: SmallPlayerButton[]][] = [
  ['it plays', {}, 'playing', 'The Long Book · p. 265', ['previous', 'pause', 'next']],
  ['the next sentence is being made', { status: 'preparing' }, 'preparing', 'Preparing audio…', ['previous', 'pause', 'next']],
  ['paused', { status: 'paused' }, 'paused', 'Paused · The Long Book', ['previous', 'play', 'next']],
  ['it waits for a note', { status: 'paused', isWaiting: true }, 'waiting', 'Paused · The Long Book', ['previous', 'play', 'next']],
  ['play was pressed meanwhile', { status: 'playing', isWaiting: true }, 'playing', 'The Long Book · p. 265', ['previous', 'pause', 'next']],
  ['read to its end', { status: 'ended' }, 'finished', 'Finished · The Long Book', ['startAgain', 'library']],
  ['stopped by a failure', { status: 'paused', hasFailed: true }, 'stopped', 'The voice stopped', []],
  ['nothing in it can be read', { pageLabel: null }, 'playing', 'The Long Book', ['previous', 'pause', 'next']],
];
for (const [name, facts, state, words, buttons] of CASES) {
  test(`the small player: ${name}`, () => {
    const shown = smallPlayer({ ...heard, ...facts }, elsewhere);
    assert.deepEqual([shown.state, shown.words.map(({ text }) => text).join(' · '), shown.buttons], [state, words, buttons]);
    assert.ok(shown.words.every(({ text, shrinks }) => shrinks === (text === 'The Long Book')), 'only the name shrinks');
  });
}

test('in the library a finished book has no way to the library', () => assert.deepEqual(smallPlayer({ ...heard, status: 'ended' }, { isLibrary: true }).buttons, ['startAgain']));

test('a long name is shortened for the eye and whole for the ear', () => {
  const title = 'A Field Guide to the Quiet Streets of Northern Towns';
  const { words, leadsTo } = smallPlayer({ ...heard, title }, elsewhere);
  assert.deepEqual([words[0].text, leadsTo], ['A Field Guide to the Quiet Streets of…', `Back to ${title}, page 265`]);
  assert.equal(smallPlayer({ ...heard, pageLabel: null }, elsewhere).leadsTo, 'Back to The Long Book');
});

test('it is there for a book that was played, on every screen but the page of the book', () => {
  assert.equal(hasSmallPlayer(null), false);
  assert.equal(hasSmallPlayer({ wasPlayed: false, isOnItsPage: false }), false, 'a book that was only opened');
  assert.equal(hasSmallPlayer({ wasPlayed: true, isOnItsPage: true }), false);
  assert.equal(hasSmallPlayer({ wasPlayed: true, isOnItsPage: false }), true);
});
