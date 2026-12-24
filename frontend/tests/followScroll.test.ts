import './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';

const app = await openApp();
after(() => app.close());
const { useFollowScroll } = await app.load<typeof import('../src/hooks/useFollowScroll.ts')>('/src/hooks/useFollowScroll.ts');

const WINDOW_HEIGHT = 800;
/** 15 % of the window. */
const CLEAR_TOP = 120;

/** A page with one sentence at `top`; scrolling to it puts it in the middle, as a browser does. */
const openPage = async (t: TestContext, { top, height }: { top: number; height: number }) => {
  const page = { top, height, scrolls: [] as string[], sizeChanged: () => {} };
  const sentence = {
    getBoundingClientRect: () => ({ top: page.top, bottom: page.top + page.height, height: page.height }),
    scrollIntoView: ({ behavior }: ScrollIntoViewOptions) => {
      page.top = (WINDOW_HEIGHT - page.height) / 2;
      page.scrolls.push(`middle, ${behavior}`);
    },
    closest: () => ({}),
  };
  const fakes = {
    innerHeight: WINDOW_HEIGHT,
    Element: class {},
    matchMedia: () => ({ matches: false }),
    scrollBy: ({ top: by = 0, behavior }: ScrollToOptions) => {
      page.top -= by;
      page.scrolls.push(`start, ${behavior}`);
    },
    ResizeObserver: class {
      constructor(changed: () => void) { page.sizeChanged = changed; }
      observe() {}
      disconnect() { page.sizeChanged = () => {}; }
    },
  };
  Object.assign(globalThis, fakes);
  t.mock.method(document, 'querySelector', () => sentence as unknown as Element);
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let clock = 0;
  t.mock.method(performance, 'now', () => clock);
  const hook = await renderHook((id: number) => useFollowScroll(id, 0), 1);
  t.after(() => hook.unmount());
  return {
    page,
    hook,
    /** The text or the window takes another size, and the sentence is somewhere else then. */
    moveTo: (next: number) => {
      page.top = next;
      page.sizeChanged();
    },
    wait: (ms: number) => {
      clock += ms;
      t.mock.timers.tick(ms);
    },
  };
};

test('the current sentence is brought back when the text around it changes its size', async (t) => {
  const { page, hook, moveTo } = await openPage(t, { top: 5000, height: 40 });
  assert.deepEqual([page.top, page.scrolls], [380, ['middle, instant']]);
  moveTo(420);
  assert.equal(page.scrolls.length, 1, 'still in view');
  moveTo(790);
  assert.deepEqual([page.top, page.scrolls.length], [380, 2]);

  await hook.after(() => { window.dispatchEvent(new Event('wheel')); });
  moveTo(5000);
  assert.equal(page.top, 5000, 'not after the reader scrolled away');
});

test('a smooth scroll to the next sentence is not cut short', async (t) => {
  const { page, hook, moveTo, wait } = await openPage(t, { top: 400, height: 40 });
  page.top = 700;
  await hook.rerender(2);
  assert.deepEqual(page.scrolls, ['middle, smooth']);
  moveTo(690);
  assert.equal(page.scrolls.length, 1);
  wait(1000);
  assert.deepEqual(page.scrolls, ['middle, smooth', 'middle, instant']);
});

test('a sentence that is higher than the window shows its start', async (t) => {
  const { page } = await openPage(t, { top: 3000, height: 900 });
  assert.deepEqual([page.top, page.scrolls], [CLEAR_TOP, ['start, instant']]);
});

test('in a low window the sentence stays below the strip at the top', async (t) => {
  const { roomOfStrip } = await app.load<typeof import('../src/hooks/reservedRoom.ts')>('/src/hooks/reservedRoom.ts');
  roomOfStrip.set(CLEAR_TOP + 10);
  t.after(() => roomOfStrip.set(0));
  const { page } = await openPage(t, { top: CLEAR_TOP + 5, height: 40 });
  assert.deepEqual(page.scrolls, ['middle, instant']);
});
