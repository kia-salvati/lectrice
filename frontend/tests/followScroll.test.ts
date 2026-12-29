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

/**
 * A page with one sentence at `top`; scrolling to it puts it where it was asked for, as a browser does. `isSkipped`: its block is too far away to be laid out
 * (`content-visibility`). Its place is a guess then, and only a scroll to the element itself has the browser lay it out.
 */
const openPage = async (t: TestContext, { top, height, isSkipped = false }: { top: number; height: number; isSkipped?: boolean }) => {
  const page = { top, height, isSkipped, scrolls: [] as string[], sizeChanged: () => {}, frame: null as (() => void) | null };
  const sentence = {
    getBoundingClientRect: () => ({ top: page.top, bottom: page.top + page.height, height: page.height }),
    scrollIntoView: ({ block, behavior }: ScrollIntoViewOptions) => {
      page.isSkipped = false;
      page.top = block === 'start' ? 0 : (WINDOW_HEIGHT - page.height) / 2;
      page.scrolls.push(`${block === 'start' ? 'top' : 'middle'}, ${behavior}`);
    },
    checkVisibility: ({ contentVisibilityAuto }: CheckVisibilityOptions = {}) => !(contentVisibilityAuto && page.isSkipped),
    closest: () => ({}),
  };
  const fakes = {
    innerHeight: WINDOW_HEIGHT,
    Element: class {},
    matchMedia: () => ({ matches: false }),
    requestAnimationFrame: (next: () => void) => {
      page.frame = next;
      return 1;
    },
    cancelAnimationFrame: () => { page.frame = null; },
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
    nextFrame: () => page.frame?.(),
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

test('a high sentence in a block that the browser has not laid out yet is really there, not only by its guessed place', async (t) => {
  const { page } = await openPage(t, { top: 3000, height: 900, isSkipped: true });
  assert.deepEqual([page.isSkipped, page.top, page.scrolls], [false, CLEAR_TOP, ['top, instant', 'start, instant']]);
});

test('the creep to a high sentence stays smooth where its block is laid out', async (t) => {
  const { page, hook } = await openPage(t, { top: 200, height: 40 });
  Object.assign(page, { top: 240, height: 900 });
  await hook.rerender(2);
  assert.deepEqual([page.top, page.scrolls], [CLEAR_TOP, ['start, smooth']]);
});

test('in a low window the sentence stays below the strip at the top', async (t) => {
  const { roomOfStrip } = await app.load<typeof import('../src/hooks/reservedRoom.ts')>('/src/hooks/reservedRoom.ts');
  roomOfStrip.set(CLEAR_TOP + 10);
  t.after(() => roomOfStrip.set(0));
  const { page } = await openPage(t, { top: CLEAR_TOP + 5, height: 40 });
  assert.deepEqual(page.scrolls, ['middle, instant']);
});

test('a panel over the text: the sentence goes right below it, and grows downwards from there', async (t) => {
  const { roomOfLookPanel } = await app.load<typeof import('../src/hooks/reservedRoom.ts')>('/src/hooks/reservedRoom.ts');
  t.after(() => roomOfLookPanel.set(0));
  const { page } = await openPage(t, { top: 380, height: 40 });
  roomOfLookPanel.set(350);
  assert.deepEqual([page.top, page.scrolls.length], [380, 0], 'it is below the panel already');
  roomOfLookPanel.set(500);
  assert.deepEqual([page.top, page.scrolls], [508, ['start, instant']]);
  for (const height of [90, 200, 400]) {
    page.height = height;
    page.sizeChanged();
    assert.equal(page.top, 508, 'its first line stays, however large the letters get');
  }
  page.height = 40;
  roomOfLookPanel.set(0);
  assert.equal(page.top, 508, 'nor does it move when the panel goes');
});

test('words that are looked at stay in view while the text above them takes its real height, until the reader scrolls', async (t) => {
  const { page, hook, moveTo, nextFrame } = await openPage(t, { top: 400, height: 40 });
  const words = { getBoundingClientRect: () => ({ top: page.top + 3000, bottom: page.top + 3020 }) } as unknown as Range;
  await hook.after(() => hook.now.lookAtWords(1, 0, () => words));
  assert.equal(hook.now.isFollowing, false);
  assert.equal(page.top + 3010, 400, 'in the middle of the clear part');
  moveTo(page.top + 900);
  nextFrame();
  assert.equal(page.top + 3010, 400, 'put right in the next frame');
  const { scrolls: { length } } = page;
  nextFrame();
  assert.equal(page.scrolls.length, length, 'in view: nothing moves');
  await hook.after(() => { window.dispatchEvent(new Event('wheel')); });
  moveTo(page.top + 900);
  nextFrame();
  assert.equal(page.scrolls.length, length);
});
