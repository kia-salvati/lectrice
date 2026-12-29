import './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { openApp } from './harness/hooks.ts';
import type { Block } from '../src/types/document.ts';
import { sectionOf, textSections } from '../src/utils/textSections.ts';

const app = await openApp();
after(() => app.close());
const { changeText, openText, showBlock } = await app.load<typeof import('../src/hooks/openText.ts')>('/src/hooks/openText.ts');
const { heardChanged } = await app.load<typeof import('../src/hooks/appearance.ts')>('/src/hooks/appearance.ts');
const { quietSetting } = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');

const paragraph = (id: number, chars: number): Block => ({ kind: 'paragraph', id, pageIndex: 1, sentences: [{ id, text: 'x'.repeat(chars), pageIndex: 1 }] });
const code = (id: number, chars: number): Block => ({ kind: 'code', id, pageIndex: 1, spoken: false, text: 'x'.repeat(chars), sentences: [] });

test('the sections hold every block once, in order, and none gets long', () => {
  const blocks = [...Array.from({ length: 500 }, (_, id) => paragraph(id, 400)), code(500, 90_000), ...Array.from({ length: 200 }, (_, at) => paragraph(501 + at, 10))];
  const sections = textSections(blocks);
  assert.deepEqual(sections.flatMap(({ first, end }) => blocks.slice(first, end)), blocks);
  assert.ok(sections.every(({ first, end }) => end > first && end - first <= 60));
  assert.equal(sectionOf(sections, 500), sections.findIndex(({ end }) => end === 501), 'the long listing ends its section');
  assert.deepEqual([sectionOf(sections, 0), sectionOf(sections, blocks.length - 1), sectionOf(sections, blocks.length), sectionOf(sections, -1)], [0, sections.length - 1, -1, -1]);
  assert.deepEqual([textSections([]), textSections([paragraph(1, 5)])], [[], [{ first: 0, end: 1 }]]);
});

const WINDOW_HEIGHT = 800;
/** Heights have fractions of a pixel, and a page scrolls by whole ones. */
const isAt = (top: number, before: number) => assert.ok(Math.abs(top - before) < 0.001, `${top}, was ${before}`);
/** A piece of work ends after two of them. */
const WORK_MS = 7;

/** A book of sections with one block each, in a window that lays out like a browser: heights follow the letters. */
const openBook = (t: TestContext, { count = 40, builtAtFirst, isListening = false }: { count?: number; builtAtFirst: number[]; isListening?: boolean }) => {
  let clock = 1000;
  let letters = 10;
  let columnWidth = 600;
  let pageTop = 0;
  const listeners = new Map<string, () => void>();
  let sizeChanged = () => {};
  const work: string[] = [];

  const newSection = (index: number) => {
    const section = {
      letters: 0,
      isBuilt: false,
      dataset: {} as Record<string, string>,
      style: { width: '' },
      get height(): number { return section.isBuilt ? (section.letters || letters) * 100.37 : 0; },
      get firstChild() { return section.isBuilt ? {} : null; },
      get children() { return section.isBuilt ? [{ getBoundingClientRect: () => section.getBoundingClientRect() }] : []; },
      getBoundingClientRect: () => {
        const top = Number.parseFloat(ruler.style.height || '0') + all.slice(0, index).reduce((sum, { height }) => sum + height, 0) - pageTop;
        return { top, bottom: top + section.height, width: columnWidth };
      },
    };
    return section;
  };
  const ruler = { style: { height: '' }, getBoundingClientRect: () => ({ width: columnWidth }) };
  const all: ReturnType<typeof newSection>[] = [];
  for (let index = 0; index < count; index += 1) all.push(newSection(index));

  t.mock.timers.enable({ apis: ['setTimeout'] });
  t.mock.method(performance, 'now', () => clock);
  Object.assign(globalThis, {
    innerHeight: WINDOW_HEIGHT,
    scrollBy: ({ top }: { top: number }) => { pageTop = Math.max(0, Math.round(pageTop + top)); },
    addEventListener: (name: string, listener: () => void) => { listeners.set(name, listener); },
    removeEventListener: (name: string) => { listeners.delete(name); },
    requestAnimationFrame: (frame: () => void) => { queueMicrotask(frame); return 0; },
    ResizeObserver: class {
      constructor(changed: () => void) { sizeChanged = changed; }
      observe() {}
      disconnect() { sizeChanged = () => {}; }
    },
  });
  Object.defineProperty(globalThis, 'scrollY', { get: () => pageTop, configurable: true });
  Object.assign(document, { querySelector: () => null, querySelectorAll: () => all });

  builtAtFirst.forEach((index) => { all[index].isBuilt = true; });
  const text = openText({
    sections: all.map((_, first) => ({ first, end: first + 1 })),
    elements: all as unknown as HTMLElement[],
    ruler: ruler as unknown as HTMLElement,
    build: (index) => {
      all[index].isBuilt = true;
      work.push(`build ${index}`);
      clock += WORK_MS;
    },
    isListening: () => isListening,
    writeLook: (section) => {
      const own = section as unknown as ReturnType<typeof newSection>;
      own.letters = letters;
      work.push(`write ${all.indexOf(own)}`);
      clock += WORK_MS;
    },
  });
  builtAtFirst.forEach(text.finish);
  work.length = 0;
  t.after(text.close);

  return {
    all,
    text,
    work,
    scrolled: () => pageTop,
    topOf: (index: number) => all[index].getBoundingClientRect().top,
    scrollTo: (top: number) => {
      pageTop = top;
      listeners.get('scroll')?.();
    },
    largerLetters: () => changeText(() => { letters = 15; }),
    narrower: () => {
      columnWidth = 300;
      sizeChanged();
    },
    /** One piece of work; the time that passes without any. */
    next: (idleMs = 4) => {
      work.length = 0;
      clock += idleMs;
      t.mock.timers.tick(idleMs);
      return [...work];
    },
    isAllDone: () => all.every((section) => section.isBuilt && section.letters === letters && section.style.width === `${columnWidth}px`),
  };
};

test('a book is built from the place outwards in short pieces of work, and what is read stays where it is', (t) => {
  const book = openBook(t, { builtAtFirst: [19, 20, 21] });
  book.scrollTo(1200);
  book.next(200);
  const at = book.topOf(20);
  let pieces = 0;
  while (!book.isAllDone()) {
    const done = book.next();
    assert.ok(done.filter((what) => what.startsWith('build')).length <= 1, `${done}`);
    if (!book.isAllDone()) isAt(book.topOf(20), at);
    pieces += 1;
    assert.ok(pieces < 60);
  }
  assert.deepEqual(book.next(1000), [], 'then nothing is left to do');
  assert.ok(Math.abs(book.topOf(20) - at) < 1);
  assert.equal(book.topOf(0), -book.scrolled(), 'and nothing is left above the text');
});

test('the sections nearest to the view come first, the ones below before the ones above', (t) => {
  const book = openBook(t, { builtAtFirst: [19, 20, 21] });
  book.scrollTo(1200);
  book.next(200);
  const order = [...Array(5)].flatMap(() => book.next()).filter((what) => what.startsWith('build'));
  assert.equal(order.length, 5);
  const distances = order.map((what) => Math.abs(Number(what.split(' ')[1]) - 20));
  assert.deepEqual(distances, [...distances].sort((a, b) => a - b));
});

test('larger letters: what is in view has them at once and stays in place, the rest follows', (t) => {
  const book = openBook(t, { builtAtFirst: [...Array(40).keys()] });
  book.scrollTo(20_300);
  book.next(200);
  const at = book.topOf(20);
  book.largerLetters();
  assert.deepEqual([book.all[20].letters, book.all[5].letters, book.all[35].letters], [15, 10, 10]);
  isAt(book.topOf(20), at);
  while (!book.isAllDone()) {
    assert.ok(book.next().length <= 2);
    if (!book.isAllDone()) isAt(book.topOf(20), at);
  }
});

test('another width of the text goes through the book in the same way', (t) => {
  const book = openBook(t, { builtAtFirst: [...Array(40).keys()] });
  book.scrollTo(20_300);
  book.next(200);
  book.narrower();
  assert.deepEqual([book.all[20].style.width, book.all[5].style.width], ['300px', '600px']);
  while (!book.isAllDone()) assert.ok(book.next().length <= 2);
});

test('while somebody scrolls, text above the view waits, because it would move the page; what comes near the view does not', (t) => {
  const book = openBook(t, { builtAtFirst: [19, 20, 21] });
  book.scrollTo(1200);
  for (let turn = 0; turn < 30; turn += 1) {
    book.scrollTo(1200 + turn);
    assert.ok(book.next().every((what) => Number(what.split(' ')[1]) > 20));
  }
  book.work.length = 0;
  const at = book.topOf(19);
  book.scrollTo(100);
  assert.ok(book.work.includes('build 18'));
  isAt(book.topOf(19), at + 1129);
});

test('whoever jumps to a part that is not there yet finds it, with its neighbours', (t) => {
  const book = openBook(t, { builtAtFirst: [0, 1] });
  showBlock(30);
  assert.deepEqual([29, 30, 31, 32].map((index) => book.all[index].isBuilt), [true, true, true, false]);
  showBlock(999);
});

for (const { isListening, pause } of [{ isListening: false, pause: 4 }, { isListening: true, pause: 40 }]) {
  test(`${pause} ms pass between two pieces of work while the voice ${isListening ? 'reads' : 'is silent'}`, (t) => {
    const book = openBook(t, { builtAtFirst: [0, 1], isListening });
    for (let turn = 0; turn < 4; turn += 1) assert.deepEqual([book.next(pause - 1).length, book.next(1).length > 0], [0, true]);
  });
}

test('a book without any text can be opened and changed, too', (t) => {
  const book = openBook(t, { count: 0, builtAtFirst: [] });
  book.largerLetters();
  book.scrollTo(10);
  assert.deepEqual(book.next(1000), []);
});

test('without a book on the screen, or after it was closed, a change is only made', (t) => {
  let changes = 0;
  changeText(() => { changes += 1; });
  const book = openBook(t, { builtAtFirst: [0, 1] });
  book.text.close();
  changeText(() => { changes += 1; });
  showBlock(3);
  assert.deepEqual([changes, book.next(1000)], [2, []]);
});

test('a section can hold a look of its own: the light page sets every colour that another theme or paper sets', () => {
  const css = readFileSync(new URL('../src/styles/tokens.css', import.meta.url), 'utf8');
  const variablesOf = (rule: string) => new Set(Array.from(rule.split('\n}')[0].matchAll(/(--[\w-]+):/g), ([, name]) => name));
  const [light, ...others] = css.split(/\[data-(?:theme|paper)="\w+"\] \{/).slice(1).map(variablesOf);
  assert.equal(others.length, 5);
  for (const other of others) assert.deepEqual([...other.difference(light)], []);
});

test('a book that becomes the heard one is written anew only where the others are to be quiet', (t) => {
  const { work, next, isAllDone, largerLetters } = openBook(t, { count: 12, builtAtFirst: [0, 1, 2] });
  largerLetters();
  while (!isAllDone()) next();
  work.length = 0;
  heardChanged();
  next();
  assert.deepEqual(work, []);
  quietSetting.set('on');
  t.after(() => quietSetting.set('off'));
  heardChanged();
  assert.deepEqual(work, ['write 0'], 'what is in view at once');
  const later = Array.from({ length: 12 }, () => next()).flat();
  assert.deepEqual(later, Array.from({ length: 11 }, (_, at) => `write ${at + 1}`), 'the rest after it');
});
