import './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import { nothing, refused, serve } from './harness/server.ts';
import type { PageImageSize } from '../src/types/api.ts';

const app = await openApp();
after(() => app.close());
const { usePagePicture } = await app.load<typeof import('../src/components/PageViewer/usePagePicture.ts')>('/src/components/PageViewer/usePagePicture.ts');
const { canTryAgain, pageProblemText } = await app.load<typeof import('../src/components/PageViewer/pageViewerText.ts')>('/src/components/PageViewer/pageViewerText.ts');

/** The browser's decoder: a page of a tall book, or bytes that are no picture. */
const decoder = { isBroken: false };
class FakeImage {
  src = '';
  naturalWidth = 1000;
  naturalHeight = 1440;
  decode(): Promise<void> { return decoder.isBroken ? Promise.reject(new DOMException('no picture', 'EncodingError')) : Promise.resolve(); }
}
Object.defineProperty(globalThis, 'Image', { value: FakeImage, configurable: true });

type Answer = ReturnType<typeof refused>;
const PNG: Answer = { status: 200, body: 'png' as BodyInit | null, contentType: 'image/png' };
const server = { asked: [] as string[], cancels: 0, answer: Promise.resolve(PNG) };
beforeEach(() => {
  Object.assign(server, { asked: [], cancels: 0, answer: Promise.resolve(PNG) });
  decoder.isBroken = false;
  serve(({ method, url, init }) => {
    if (method === 'DELETE') {
      server.cancels += 1;
      return nothing;
    }
    assert.ok(new Headers(init.headers).get('X-Request-Id'), 'a page can be cancelled');
    server.asked.push(`${url.pathname.replace('/api/documents/lamp-book/', '')}${url.search}`);
    return server.answer;
  });
});

const openPage = async (t: TestContext, page: number, size: PageImageSize | null = 'fit') => {
  t.mock.method(console, 'error', () => {});
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const hook = await renderHook((props: { page: number; size: PageImageSize | null }) => usePagePicture('lamp-book', props.page, props.size), { page, size });
  t.after(() => hook.unmount());
  return { hook, wait: (ms: number) => hook.after(() => t.mock.timers.tick(ms)) };
};

test('a page is asked for and shown in its own shape', async (t) => {
  const { hook, wait } = await openPage(t, 7);
  assert.equal(hook.now.picture.status, 'loading');
  await wait(150);
  assert.deepEqual(server.asked, ['pages/7/image?size=fit']);
  const { picture } = hook.now;
  assert.ok(picture.status === 'ready');
  assert.equal(picture.ratio, 1000 / 1440);
});

test('leafing on fast asks only for the page it stops at', async (t) => {
  const { hook, wait } = await openPage(t, 7);
  for (const page of [8, 9, 10]) await hook.rerender({ page, size: 'fit' });
  await wait(150);
  assert.deepEqual(server.asked, ['pages/10/image?size=fit']);
});

test('a page that waits for its turn says so, and leaving it cancels it on the server', async (t) => {
  server.answer = new Promise(() => {});
  const { hook, wait } = await openPage(t, 7);
  await wait(2999);
  assert.deepEqual(hook.now.picture, { status: 'loading', isBusy: false });
  await wait(1);
  assert.deepEqual(hook.now.picture, { status: 'loading', isBusy: true });
  await hook.rerender({ page: 8, size: 'fit' });
  assert.deepEqual([server.cancels, hook.now.picture], [1, { status: 'loading', isBusy: false }]);
  await wait(150);
  await hook.unmount();
  assert.equal(server.cancels, 2);
});

test('a page that cannot be drawn says why and can be tried again', async (t) => {
  server.answer = Promise.resolve(refused('PdfReadFailed', 1011, 'x', 422));
  const { hook, wait } = await openPage(t, 7);
  await wait(150);
  const { picture } = hook.now;
  assert.ok(picture.status === 'failed');
  assert.deepEqual([pageProblemText(picture.error), canTryAgain(picture.error)], ['This page could not be drawn safely.', true]);
  server.answer = Promise.resolve(PNG);
  await hook.after(() => hook.now.retry());
  await wait(150);
  assert.equal(hook.now.picture.status, 'ready');
});

test('a damaged copy of the PDF says what repairs it, and offers no try that cannot help', async (t) => {
  for (const [name, code, status] of [['PdfInvalid', 1003, 422], ['PageNotFound', 1104, 404]] as const) {
    await t.test(name, async (t) => {
      server.answer = Promise.resolve(refused(name, code, 'raw message', status));
      const { hook, wait } = await openPage(t, 7);
      await wait(150);
      const { picture } = hook.now;
      assert.ok(picture.status === 'failed');
      assert.match(pageProblemText(picture.error), /copy of this PDF is damaged.*Add the PDF again/);
      assert.equal(canTryAgain(picture.error), false);
    });
  }
});

test('an answer that is no picture is a failure, not an empty window', async (t) => {
  decoder.isBroken = true;
  const { hook, wait } = await openPage(t, 7);
  await wait(150);
  assert.equal(hook.now.picture.status, 'failed');
});

test('nothing is asked for while the closer picture is not wanted', async (t) => {
  const { wait } = await openPage(t, 7, null);
  await wait(10_000);
  assert.deepEqual(server.asked, []);
});
