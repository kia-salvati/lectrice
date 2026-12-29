import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { restOfWav } from '../src/utils/restOfWav.ts';

const HEAD_BYTES = 44;
const RATE = 24_000;

/** As the server writes it: the sample at each place is its number. */
const clipOf = (samples: number): Blob => {
  const view = new DataView(new ArrayBuffer(HEAD_BYTES + 2 * samples));
  const say = (at: number, text: string) => [...text].forEach((letter, index) => view.setUint8(at + index, letter.charCodeAt(0)));
  say(0, 'RIFF');
  view.setUint32(4, 36 + 2 * samples, true);
  say(8, 'WAVEfmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, RATE, true);
  view.setUint32(28, 2 * RATE, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  say(36, 'data');
  view.setUint32(40, 2 * samples, true);
  for (let index = 0; index < samples; index += 1) view.setInt16(HEAD_BYTES + 2 * index, index % 30_000, true);
  return new Blob([view.buffer], { type: 'audio/wav' });
};
const bytesOf = async (clip: Blob) => new Uint8Array(await clip.arrayBuffer());
const firstSample = async (clip: Blob) => new DataView(await clip.arrayBuffer()).getInt16(HEAD_BYTES, true);

for (const from of [0, 0.25, 0.50003, 0.9]) {
  test(`what is left of a clip from ${from} on is what the server would have written for it`, async () => {
    const rest = restOfWav(clipOf(RATE), from);
    const left = RATE - Math.floor(RATE * from);
    const expected = await bytesOf(clipOf(left));
    assert.deepEqual([rest.type, rest.size], ['audio/wav', expected.length]);
    assert.deepEqual((await bytesOf(rest)).slice(0, HEAD_BYTES), expected.slice(0, HEAD_BYTES));
    assert.equal(await firstSample(rest), RATE - left);
  });
}

test('a rest can be cut again', async () => {
  const rest = restOfWav(restOfWav(clipOf(RATE), 0.5), 0.5);
  assert.deepEqual([rest.size, await firstSample(rest)], [HEAD_BYTES + RATE / 2, (RATE * 3) / 4]);
});

test('at its very end a little of the quiet stays, and a clip that is shorter than that stays whole', () => {
  const restAtEnd = (samples: number) => (restOfWav(clipOf(samples), 1).size - HEAD_BYTES) / 2 / RATE;
  assert.ok(restAtEnd(RATE) > 0.05 && restAtEnd(RATE) < 0.09, 'less than the quiet that every clip ends with');
  assert.equal(restAtEnd(1000), 1000 / RATE);
});

test('the server still writes the clips that are cut here: 16 bit whole numbers in one channel, after a head of 44 bytes', () => {
  const encoder = readFileSync(new URL('../../backend/crates/lectrice-infra/src/speech/wav.rs', import.meta.url), 'utf8');
  for (const line of ['const MONO: u16 = 1;', 'const BITS_PER_SAMPLE: u16 = 16;', 'const HEADER_BYTES: usize = 44;', 'WavSpec { channels: MONO, sample_rate, bits_per_sample: BITS_PER_SAMPLE, sample_format: SampleFormat::Int }']) {
    assert.ok(encoder.includes(line), `restOfWav.ts must follow: ${line}`);
  }
});
