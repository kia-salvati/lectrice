import { FakeElement, pressKey } from './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';

const app = await openApp();
after(() => app.close());
const { useTextPress, SECOND_PRESS_MS } = await app.load<typeof import('../src/pages/ReaderPage/useTextPress.ts')>('/src/pages/ReaderPage/useTextPress.ts');

/** The voice is at sentence 7; whoever listens elsewhere needs a moment to arrive (`arrive`). */
const openText = async (t: TestContext) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const told: string[] = [];
  const hook = await renderHook((placeId: number) => useTextPress<number, number>({
    placeId,
    go: (id) => {
      told.push(`go ${id}`);
      return placeId;
    },
    takeBack: (id) => { told.push(`back to ${id}`); },
  }), 7);
  const text = new FakeElement('[data-text-section]');
  const button = new FakeElement('button');
  const event = (type: string, path: FakeElement[]) => hook.after(() => {
    window.dispatchEvent(Object.defineProperty(new Event(type), 'composedPath', { value: () => path }));
  });
  return {
    hook,
    told,
    /** As the page does it: the button goes down, then the click comes. */
    press: async (id: number, clickCount = 1) => {
      await event('mousedown', [text]);
      await hook.after(() => hook.now.began(clickCount));
      if (clickCount === 1) await hook.after(() => hook.now.press(id, { sentenceId: id, blockIndex: 0 }));
    },
    pressSign: () => event('mousedown', [button, text]),
    pressBeside: () => event('mousedown', []),
    event,
    wait: (ms: number) => hook.after(() => t.mock.timers.tick(ms)),
    get marked() { return hook.now.marked?.sentenceId ?? null; },
  };
};

test('one press: marked at once, moved when no second one came, and marked until the voice is there', async (t) => {
  const text = await openText(t);
  await text.press(40);
  assert.deepEqual([text.marked, text.hook.now.isSettled], [40, false]);
  await text.wait(SECOND_PRESS_MS - 1);
  assert.deepEqual(text.told, []);
  await text.wait(1);
  assert.deepEqual([text.told, text.marked, text.hook.now.isSettled], [['go 40'], 40, true]);
  await text.hook.rerender(40);
  assert.equal(text.marked, null);
  await text.hook.rerender(7);
  assert.equal(text.marked, null, 'an old mark never comes back');
  await text.hook.unmount();
  assert.deepEqual(text.told, ['go 40']);
});

test('a double-click, and a triple one, move nothing', async (t) => {
  const text = await openText(t);
  await text.press(40);
  await text.wait(120);
  await text.press(40, 2);
  assert.equal(text.marked, null);
  await text.press(40, 3);
  await text.wait(1000);
  await text.hook.unmount();
  assert.deepEqual(text.told, []);
});

test('a slow double-click is taken back, once', async (t) => {
  const text = await openText(t);
  await text.press(40);
  await text.wait(SECOND_PRESS_MS + 80);
  await text.hook.rerender(40);
  await text.press(40, 2);
  await text.press(40, 3);
  assert.deepEqual(text.told, ['go 40', 'back to 7']);
  await text.hook.unmount();
});

test('a double-click somewhere else takes nothing back', async (t) => {
  const text = await openText(t);
  await text.press(40);
  await text.wait(SECOND_PRESS_MS);
  await text.hook.after(() => text.hook.now.began(1));
  await text.hook.after(() => text.hook.now.began(2));
  assert.deepEqual(text.told, ['go 40']);
  await text.hook.unmount();
});

test('another sentence pressed at once takes the place of the first', async (t) => {
  const text = await openText(t);
  await text.press(40);
  await text.wait(200);
  await text.press(50);
  await text.wait(200);
  assert.deepEqual([text.told, text.marked], [[], 50]);
  await text.wait(50);
  assert.deepEqual(text.told, ['go 50']);
  await text.hook.unmount();
});

test('the sentence that is read ends while a press waits: the mark stays, and the way back leads to the next one', async (t) => {
  const text = await openText(t);
  await text.press(40);
  await text.wait(100);
  await text.hook.rerender(8);
  assert.equal(text.marked, 40);
  await text.wait(150);
  await text.press(40, 2);
  assert.deepEqual(text.told, ['go 40', 'back to 8']);
  await text.hook.unmount();
});

test('whatever else is done comes after the press, so that no longer waits', async (t) => {
  const does: [string, (text: Awaited<ReturnType<typeof openText>>) => Promise<void>][] = [
    ['a key', (text) => text.hook.after(() => { pressKey(' '); })],
    ['the wheel', (text) => text.event('wheel', [])],
    ['a bookmark sign or a page number', (text) => text.pressSign()],
    ['a button beside the text', (text) => text.pressBeside()],
    ['the book is left', (text) => text.hook.unmount()],
  ];
  for (const [name, act] of does) {
    const text = await openText(t);
    await text.press(40);
    await act(text);
    assert.deepEqual(text.told, ['go 40'], name);
    await text.wait(1000);
    assert.deepEqual(text.told, ['go 40'], `${name}: only once`);
    await text.hook.unmount();
    t.mock.timers.reset();
  }
});
