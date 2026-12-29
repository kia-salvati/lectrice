import './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';

const app = await openApp();
after(() => app.close());
const { useFileDrop } = await app.load<typeof import('../src/hooks/useFileDrop.ts')>('/src/hooks/useFileDrop.ts');

interface Carried { types: string[]; files?: string[]; }

const openWindow = async (t: TestContext, hearsWithheld = true) => {
  const heard: string[] = [];
  const hook = await renderHook(useFileDrop, {
    onFiles: (files: File[]) => { heard.push(files.map(({ name }) => name).join()); },
    onWithheld: hearsWithheld ? () => { heard.push('withheld'); } : undefined,
  });
  t.after(() => hook.unmount());
  const drag = (kind: string, { types, files = [] }: Carried = { types: [] }) => hook.after(() => {
    window.dispatchEvent(Object.assign(new Event(kind), { dataTransfer: { types, files: files.map((name) => new File([], name)) } }));
  });
  const drop = async (carried: Carried) => {
    await drag('dragenter', carried);
    const wasOver = hook.now;
    await drag('drop', carried);
    assert.equal(hook.now, false);
    return wasOver;
  };
  return { hook, heard, drag, drop };
};

test('a browser that gives the files is asked for nothing else', async (t) => {
  const { heard, drop } = await openWindow(t);
  assert.equal(await drop({ types: ['Files'], files: ['a.pdf', 'b.pdf'] }), true);
  assert.equal(await drop({ types: ['text/uri-list'], files: ['c.pdf'] }), true, 'WebKitGTK before 2.50');
  assert.deepEqual(heard, ['a.pdf,b.pdf', 'c.pdf']);
});

test('files that the browser keeps from the page are told, once for each drop', async (t) => {
  const { heard, drop } = await openWindow(t);
  assert.equal(await drop({ types: ['text/uri-list'] }), true);
  await drop({ types: ['Files'] });
  assert.deepEqual(heard, ['withheld', 'withheld']);
});

test('dropped text, and what is dragged inside of the page, is nobody’s file', async (t) => {
  const { heard, drag, drop } = await openWindow(t);
  assert.equal(await drop({ types: ['text/plain', 'text/html'] }), false);
  await drag('dragstart');
  assert.equal(await drop({ types: ['text/uri-list', 'text/html'] }), false, 'a link or a picture of the page');
  await drag('dragend');
  assert.deepEqual(heard, []);
  await drop({ types: ['text/uri-list'] });
  assert.deepEqual(heard, ['withheld'], 'the next drag comes from outside again');
});

test('the plain web page has nobody to ask, and nothing happens', async (t) => {
  const { heard, drop } = await openWindow(t, false);
  await drop({ types: ['Files'] });
  assert.deepEqual(heard, []);
});

/**
 * A drag as WebKit tells it (`EventHandler::updateDragAndDrop`): a movement into another part of the page is only a `dragenter`, one inside of it a `dragover`,
 * and `drop` comes only when the page prevented the last of them. GTK tells no movement while the hand rests.
 */
const webKitDrag = async (hook: { after: (action: () => void) => Promise<void> }, types: string[], parts: string[]) => {
  const tell = async (kind: string) => {
    const event = Object.assign(new Event(kind, { cancelable: true }), { dataTransfer: { types, files: [] } });
    await hook.after(() => { window.dispatchEvent(event); });
    return event.defaultPrevented;
  };
  let isTaken = false;
  for (const [at, part] of parts.entries()) isTaken = await tell(part === parts[at - 1] ? 'dragover' : 'dragenter');
  if (isTaken) await tell('drop');
};

test('files are heard wherever they are let go, also when the last movement led into another part of the page', async (t) => {
  const { heard, hook } = await openWindow(t);
  const preventAsApp = (event: Event) => event.preventDefault();
  window.addEventListener('dragover', preventAsApp);
  t.after(() => window.removeEventListener('dragover', preventAsApp));
  const files = ['text/uri-list'];
  await webKitDrag(hook, files, ['margin', 'text', 'text']);
  assert.deepEqual(heard, ['withheld']);
  await webKitDrag(hook, files, ['margin', 'text', 'text', 'gap']);
  assert.deepEqual(heard, ['withheld', 'withheld']);
  await webKitDrag(hook, files, ['margin']);
  assert.deepEqual(heard, ['withheld', 'withheld', 'withheld']);
});

test('text that is dragged stays the browser’s, as it was', async (t) => {
  const { hook, drag } = await openWindow(t);
  const isTaken = async (types: string[]) => {
    const event = Object.assign(new Event('dragenter', { cancelable: true }), { dataTransfer: { types, files: [] } });
    await hook.after(() => { window.dispatchEvent(event); });
    return event.defaultPrevented;
  };
  assert.equal(await isTaken(['text/plain', 'text/html']), false);
  await drag('dragstart');
  assert.equal(await isTaken(['text/uri-list', 'text/html']), false, 'a link or a picture of the page');
  await drag('dragend');
});

test('a dragged part of the page that is taken off meanwhile hears the end alone: files are taken again after it', async (t) => {
  const { hook, heard, drop } = await openWindow(t);
  const row = new EventTarget();
  await hook.after(() => { window.dispatchEvent(Object.defineProperty(new Event('dragstart'), 'target', { value: row })); });
  await drop({ types: ['text/uri-list', 'text/html'] });
  assert.deepEqual(heard, [], 'it is still the page’s own');
  await hook.after(() => { row.dispatchEvent(new Event('dragend')); });
  assert.equal(await drop({ types: ['text/uri-list'] }), true);
  assert.deepEqual(heard, ['withheld']);
});
