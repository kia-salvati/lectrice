import { storage } from './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { json, serve } from './harness/server.ts';

storage.setItem('lectrice.voice', 'bf_emma');
const app = await openApp();
after(() => app.close());
const { useVoices } = await app.load<typeof import('../src/hooks/useVoices.ts')>('/src/hooks/useVoices.ts');
const { voiceSetting } = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');

const voice = (id: string) => ({ id, name: id, language: 'en-US', gender: 'female' });

test('the kept voice is used, a restored one at once, and one the model lacks leaves the default without being forgotten', async (t) => {
  serve(() => json({ voices: [voice('af_heart'), voice('bf_emma'), voice('am_adam')], defaultVoiceId: 'af_heart' }));
  const hook = await renderHook(useVoices, undefined);
  t.after(() => hook.unmount());
  assert.equal(hook.now.selectedVoiceId, 'bf_emma');
  await hook.after(() => voiceSetting.set('am_adam'));
  assert.equal(hook.now.selectedVoiceId, 'am_adam');
  await hook.after(() => voiceSetting.set('zz_gone'));
  assert.deepEqual([hook.now.selectedVoiceId, storage.getItem('lectrice.voice')], ['af_heart', 'zz_gone']);
});
