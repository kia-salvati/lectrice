import './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import type { DesktopCommands } from '../src/desktop/commands/types.ts';

const app = await openApp();
after(() => app.close());
const { useWindowClosing } = await app.load<typeof import('../src/desktop/hooks/useWindowClosing.ts')>('/src/desktop/hooks/useWindowClosing.ts');
const { setOpenDraft } = await app.load<typeof import('../src/hooks/leftNotes.ts')>('/src/hooks/leftNotes.ts');

/** A note is open, and the shell asks whether the window may close. */
const closeWindow = async (t: TestContext) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let ask = () => {};
  const told: string[] = [];
  const commands = {
    noteOpen: async () => {},
    onWindowClosing: (listener: () => void) => {
      ask = listener;
      return () => {};
    },
    windowCloseAnswer: async (mayClose: boolean) => { told.push(`may close: ${mayClose}`); },
  } as unknown as DesktopCommands;
  const page = await renderHook(useWindowClosing, commands);
  await page.after(() => setOpenDraft({
    isWriting: true,
    unsaved: () => null,
    finish: async () => {
      told.push('saved');
      return true;
    },
  }));
  t.after(async () => {
    await page.after(() => setOpenDraft(null));
    await page.unmount();
  });
  const listening = new Set<string>();
  const { addEventListener, removeEventListener } = window;
  t.mock.method(window, 'addEventListener', (...args: Parameters<typeof addEventListener>) => {
    listening.add(args[0]);
    addEventListener.apply(window, args);
  });
  t.mock.method(window, 'removeEventListener', (...args: Parameters<typeof removeEventListener>) => {
    listening.delete(args[0]);
    removeEventListener.apply(window, args);
  });
  await page.after(() => ask());
  const pass = (ms: number) => page.after(() => t.mock.timers.tick(ms));
  const type = (event: 'keydown' | 'input') => page.after(() => { window.dispatchEvent(new Event(event)); });
  return { told, listening, pass, type };
};
const DONE = ['saved', 'may close: true'];

test('nobody types: the note is saved after a short moment, and nothing listens any more', async (t) => {
  const { told, listening, pass } = await closeWindow(t);
  assert.deepEqual([...listening], ['keydown', 'input']);
  await pass(199);
  assert.deepEqual(told, []);
  await pass(1);
  assert.deepEqual([told, listening.size], [DONE, 0]);
  await pass(2000);
  assert.deepEqual(told, DONE, 'answered once');
});

for (const event of ['keydown', 'input'] as const) {
  test(`letters that arrive after the question (${event}) are waited for`, async (t) => {
    const { told, pass, type } = await closeWindow(t);
    for (let letter = 0; letter < 3; letter += 1) {
      await pass(150);
      await type(event);
    }
    await pass(199);
    assert.deepEqual(told, []);
    await pass(1);
    assert.deepEqual(told, DONE);
  });
}

test('somebody who types on is not waited for longer than a second', async (t) => {
  const { told, listening, pass, type } = await closeWindow(t);
  for (let letter = 0; letter < 9; letter += 1) {
    await pass(100);
    await type('keydown');
  }
  await pass(99);
  assert.deepEqual(told, []);
  await pass(1);
  assert.deepEqual([told, listening.size], [DONE, 0]);
});
