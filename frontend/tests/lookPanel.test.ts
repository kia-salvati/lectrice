import { storage } from './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';

const app = await openApp();
after(() => app.close());
beforeEach(() => storage.clear());

test('one panel at a time: another one that opens closes "Aa", and it doesn\'t come back by itself', async (t) => {
  const { useLookPanel } = await app.load<typeof import('../src/pages/ReaderPage/useLookPanel.ts')>('/src/pages/ReaderPage/useLookPanel.ts');
  const look = await renderHook((isAnotherOpen: boolean) => useLookPanel(isAnotherOpen), false);
  t.after(look.unmount);
  assert.equal(look.now.isOpen, false);
  await look.after(() => look.now.open());
  assert.equal(look.now.isOpen, true);
  await look.rerender(true);
  assert.equal(look.now.isOpen, false);
  await look.rerender(false);
  assert.equal(look.now.isOpen, false);
  await look.after(() => look.now.open());
  await look.after(() => look.now.close());
  assert.equal(look.now.isOpen, false);
});
