import { FakeAudio } from './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, serve } from './harness/server.ts';

const app = await openApp();
after(() => app.close());
const { useVoiceSample } = await app.load<typeof import('../src/desktop/hooks/useVoiceSample.ts')>('/src/desktop/hooks/useVoiceSample.ts');

serve(({ url }) => (url.pathname.endsWith('/sample')
  ? { status: 200, body: 'wav' }
  : json({ defaultVoiceId: 'af_heart', voices: [{ id: 'af_heart', name: 'Heart', language: 'en-US', gender: 'female' }] })));

test('the voice sample plays, stops at a press or at its end, and leaves a clip alone that is being opened', async () => {
  const first = await renderHook(useVoiceSample, true);
  await first.after(() => first.now.toggle());
  const audio = FakeAudio.current;
  assert.deepEqual([first.now.state, audio.paused], ['playing', false]);
  await first.after(() => first.now.toggle());
  assert.deepEqual([first.now.state, audio.paused, audio.src], ['idle', true, null]);
  await first.after(() => first.now.toggle());
  await first.after(() => { audio.dispatchEvent(new Event('ended')); });
  assert.deepEqual([first.now.state, first.now.failed], ['idle', false]);

  audio.opensByHand = true;
  await first.after(() => first.now.toggle());
  await first.unmount();
  assert.deepEqual([audio.touchedWhileOpening, audio.paused], [0, true]);
  const second = await renderHook(useVoiceSample, true);
  await second.after(() => second.now.toggle());
  assert.equal(second.now.state, 'loading', 'the one before is still being opened');
  await second.after(() => audio.open());
  assert.deepEqual([second.now.state, FakeAudio.current === audio, audio.touchedWhileOpening], ['playing', true, 0]);
  await second.after(() => {
    audio.isOpening = false;
    audio.dispatchEvent(new Event('error'));
  });
  assert.deepEqual([second.now.state, second.now.failed], ['idle', true]);
  await second.unmount();
});
