import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import type { AppErrorName } from '../src/types/errors.ts';
import { answerToFailure } from '../src/utils/audioErrors.ts';
import type { FailureAnswer, SentenceTry } from '../src/utils/audioErrors.ts';
import { voiceFailureText } from '../src/utils/voiceFailureText.ts';
import { playerMessageText } from '../src/utils/playerMessageText.ts';

type FailureCase = FailureAnswer & { name: string; tried: SentenceTry[]; leftOut: number; failure: AppErrorName; };
const shared = JSON.parse(readFileSync(new URL('../../shared-cases/audio-errors.json', import.meta.url), 'utf8')) as { messages: Record<string, { text: string | null }>; cases: FailureCase[] };

for (const { name, tried, leftOut, failure, does, says } of shared.cases) {
  test(`a sentence that can't be heard: ${name}`, () => assert.deepEqual(answerToFailure(failure, { tried, leftOut }), { does, says }));
}

test('only here: a server that is gone stops at once, a book that is gone is asked for once more', () => {
  const nothingBefore = { tried: [], leftOut: 0 };
  assert.deepEqual(answerToFailure('NetworkError', nothingBefore), { does: 'stop', says: 'noServer' });
  assert.deepEqual([answerToFailure('DocumentNotFound', nothingBefore).does, answerToFailure('DocumentDamaged', nothingBefore).does], ['readBookAgain', 'readBookAgain']);
});

test('the words of a failure', () => {
  assert.equal(playerMessageText('sentenceLeftOut'), shared.messages.sentenceLeftOut.text);
  assert.equal(voiceFailureText({ reason: 'voiceStopped', detail: 'Speech generation failed.' }), `${shared.messages.voiceStopped.text} Speech generation failed.`);
  assert.match(voiceFailureText({ reason: 'noSound', detail: '' }), /sound output doesn't work/);
  assert.equal(voiceFailureText({ reason: 'noServer', detail: "Can't reach the Lectrice server. Is it running?" }), "The voice stopped. Can't reach the Lectrice server. Is it running?");
  assert.equal(voiceFailureText({ reason: 'noVoice', detail: '' }), 'The voice stopped.');
});
