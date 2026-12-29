import './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import type { EngineStatus, VoiceTrouble } from '../src/desktop/commands/types.ts';

const app = await openApp();
after(() => app.close());
const { useNoVoiceDialog } = await app.load<typeof import('../src/desktop/hooks/useNoVoiceDialog.ts')>('/src/desktop/hooks/useNoVoiceDialog.ts');

const DAMAGED: VoiceTrouble = { reason: 'voiceFiles', memory: null };

test('the window about a lost voice opens once for each loss and each failed try, and stays during a try', async (t) => {
  const dialog = await renderHook(({ engine, isTrying }: { engine: EngineStatus | null; isTrying: boolean }) => useNoVoiceDialog(engine, engine === 'failed' ? DAMAGED : null, isTrying), { engine: null, isTrying: false });
  t.after(() => dialog.unmount());
  const isOpenAt = async (engine: EngineStatus | null, isTrying = false) => {
    await dialog.rerender({ engine, isTrying });
    return dialog.now.isOpen;
  };
  assert.equal(await isOpenAt('ready'), false);
  assert.equal(await isOpenAt('failed'), true);
  await dialog.after(() => dialog.now.close());
  assert.equal(await isOpenAt('failed'), false, 'closed is closed');
  assert.equal(await isOpenAt('failed', true), false, 'Play tries it without the window');
  assert.equal(await isOpenAt('failed'), true, 'the shell was too quick to be seen loading');
  assert.equal(await isOpenAt('failed', true), true);
  assert.equal(await isOpenAt('loading', true), true);
  assert.equal(dialog.now.trouble?.reason, 'voiceFiles', 'its buttons stay the same');
  assert.equal(await isOpenAt('failed', true), true);
  assert.equal(await isOpenAt('loading', true), true);
  assert.equal(await isOpenAt('ready'), false);
});
