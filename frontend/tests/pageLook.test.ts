import { storage } from './harness/browser.ts';
import { after, beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { openApp } from './harness/hooks.ts';
import type { PageShape, Paper } from '../src/utils/pageLook.ts';

interface Colours { background: string; second: string; text: string; muted: string; accent: string; sentence: string; sentenceText: string; quiet: string; }
interface SharedPaper { id: Paper; theme: string; storedTheme: string; least: number; colours: Colours | null; }
interface Shared {
  letters: { id: PageShape['letters']; font: string | null; size: number; lineHeight: number }[];
  lines: { id: PageShape['lines']; computer: number }[];
  spacing: { id: PageShape['spacing']; letters: number; words: number }[];
  width: { id: PageShape['width']; computer: { text: number } }[];
  textSizes: { usual: number; sizes: { size: number; percent: number }[] };
  readyPages: (PageShape & { id: string })[];
  readyPageCases: (PageShape & { name: string; is: string | null })[];
  papers: { pairs: [keyof Colours, keyof Colours][]; contrastCases: { a: string; b: string; is: number }[]; values: SharedPaper[] };
  backupCases: { name: string; theme?: string; page?: object; paper: Paper | null }[];
}
const fileOf = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const shared = JSON.parse(fileOf('../shared-cases/page-look.json')) as Shared;

const app = await openApp();
after(() => app.close());
const look = await app.load<typeof import('../src/utils/pageLook.ts')>('/src/utils/pageLook.ts');
const { DEFAULT_TEXT_SIZE, TEXT_SIZES, textSizePercent } = await app.load<typeof import('../src/utils/textSize.ts')>('/src/utils/textSize.ts');
const settings = await app.load<typeof import('../src/hooks/settings.ts')>('/src/hooks/settings.ts');
const { lettersInPage, prepareLetters, startAppearance, writeLook, writeTextLook } = await app.load<typeof import('../src/hooks/appearance.ts')>('/src/hooks/appearance.ts');
const { changePageLook } = await app.load<typeof import('../src/hooks/pageLook.ts')>('/src/hooks/pageLook.ts');
const { applyBackup } = await app.load<typeof import('../src/utils/backupSettings.ts')>('/src/utils/backupSettings.ts');

const USUAL: PageShape = { letters: 'usual', lines: 'usual', spacing: 'usual', width: 'usual' };

beforeEach(() => {
  changePageLook({ ...USUAL, paper: 'system', quiet: false });
  storage.clear();
});

test('names, order and numbers are the ones every app shares', () => {
  const ids = (values: { id: string }[]) => values.map(({ id }) => id);
  assert.deepEqual([look.PAPERS, look.LETTERS, look.LINES, look.SPACINGS, look.WIDTHS], [shared.papers.values, shared.letters, shared.lines, shared.spacing, shared.width].map(ids));
  assert.deepEqual(TEXT_SIZES.map((px) => ({ size: px, percent: textSizePercent(px) })), shared.textSizes.sizes);
  assert.equal(DEFAULT_TEXT_SIZE, shared.textSizes.usual);
  assert.deepEqual(look.READY_PAGE_NAMES.map((id) => ({ id, ...look.READY_PAGES[id] })), shared.readyPages);
  for (const { name, is, ...shape } of shared.readyPageCases) assert.equal(look.readyPageOf(shape), is, name);
  assert.deepEqual(shared.readyPages.map(look.readyPageOf), ids(shared.readyPages));
});

test('each value reaches the stylesheet as the shared number', () => {
  const near = (value: string, expected: number) => assert.ok(Math.abs(Number.parseFloat(value) - expected) < 0.0001, `${value}, not ${expected}`);
  for (const { id, computer } of shared.lines) near(look.shapeVariables({ ...USUAL, lines: id })['--line-factor'], computer / shared.lines[0].computer);
  for (const { id, computer } of shared.width) assert.equal(look.shapeVariables({ ...USUAL, width: id })['--text-width'], `${computer.text}em`);
  for (const { id, font, size, lineHeight } of shared.letters) {
    for (const spacing of shared.spacing) {
      const variables = look.shapeVariables({ ...USUAL, letters: id, spacing: spacing.id });
      near(variables['--line-factor'], size * lineHeight);
      near(variables['--letter-space'], spacing.letters * size);
      near(variables['--word-space'], spacing.words * size);
      assert.equal(variables['--text-letters'], font === null ? 'var(--serif)' : `"${font}", var(--serif)`);
      assert.equal(variables['--aside-letters'], font === null ? 'var(--sans)' : `"${font}", var(--sans)`);
    }
  }
});

test('the usual page sets what the stylesheet has anyway', () => {
  const css = fileOf('src/styles/tokens.css');
  for (const [name, value] of Object.entries(look.shapeVariables(USUAL))) assert.ok(css.includes(`${name}: ${value};`), name);
});

/** What `:root` and `[data-theme]` or `[data-paper]` say, the later over the earlier one, as in a browser. */
const coloursOf = (theme: string, paper: string): Record<string, string> => {
  const css = fileOf('src/styles/tokens.css');
  const rule = (selector: string) => (css.split(`${selector} {`)[1] ?? '').split('\n}')[0];
  return Object.fromEntries(['[data-theme="light"]', `[data-theme="${theme}"]`, `[data-paper="${paper}"]`].flatMap((selector) => Array.from(rule(selector).matchAll(/(--[\w-]+): (#[0-9a-f]{6});/g), ([, name, colour]) => [name, colour])));
};
const NAME_IN_CSS: Record<keyof Colours, string> = { background: '--bg', second: '--bg2', text: '--fg', muted: '--fg2', accent: '--accent', sentence: '--hl', sentenceText: '--hl-fg', quiet: '--quiet' };

const luminance = (colour: string): number => {
  const [red, green, blue] = [1, 3, 5].map((at) => Number.parseInt(colour.slice(at, at + 2), 16) / 255).map((value) => (value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4));
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
};
const contrast = (one: string, other: string): number => {
  const [dark, light] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (light + 0.05) / (dark + 0.05);
};

test('every pair of colours can be read on every paper', () => {
  for (const { a, b, is } of shared.papers.contrastCases) assert.ok(Math.abs(contrast(a, b) - is) < 0.006, `${a} on ${b}: ${contrast(a, b)}`);
  for (const { id, colours, least } of shared.papers.values) {
    if (colours === null) continue;
    const shown = coloursOf(look.shownThemeOf(id as Exclude<Paper, 'system'>), id);
    for (const [name, inCss] of Object.entries(NAME_IN_CSS)) assert.equal(shown[inCss], colours[name as keyof Colours], `${id}: ${name}`);
    const atLeast = (one: string, other: string, wanted: number) => assert.ok(contrast(shown[one], shown[other]) >= wanted, `${id}: ${one} on ${other} is ${contrast(shown[one], shown[other])}`);
    for (const [one, other] of shared.papers.pairs) atLeast(NAME_IN_CSS[one], NAME_IN_CSS[other], least);
    // What only the computer has: buttons, messages, a danger button (the page's colour on that of an error), edges, and the line under a word that was found.
    for (const [one, other] of [['--on-accent', '--accent'], ['--err-fg', '--err-bg'], ['--err-fg', '--bg'], ['--err-fg', '--bg2']]) atLeast(one, other, least);
    for (const [one, other] of [['--control-line', '--bg'], ['--control-line', '--bg2'], ['--accent', '--hl'], ['--accent', '--line']]) atLeast(one, other, 3);
    if (least === 7) atLeast('--line', '--bg', 3);
  }
});

test('the light and the dark page are what they were', () => {
  const before = { light: '#ffffff #f3f3ef #1c1f24 #5b636d #d3d3cd #8a8a84 #1d5fae #ffffff #ffe58f #1c1f24 #fbe7e5 #8b1a12', dark: '#121417 #1c1f24 #e8e6e1 #a8adb5 #363a41 #6e737c #8ab8ff #0b1a33 #4d4214 #fff6d8 #44181a #f4b1ad' };
  for (const [theme, colours] of Object.entries(before)) {
    const now = coloursOf(theme, theme);
    assert.equal(['--bg', '--bg2', '--fg', '--fg2', '--line', '--control-line', '--accent', '--on-accent', '--hl', '--hl-fg', '--err-bg', '--err-fg'].map((name) => now[name]).join(' '), colours);
  }
});

/** The settings as the page finds them when it starts with this in its storage. */
const startWith = async (stored: Record<string, string>) => {
  storage.clear();
  Object.entries(stored).forEach(([key, value]) => storage.setItem(`lectrice.${key}`, value));
  const fresh = await openApp();
  try {
    const { paperSetting, themeSetting, pageShape, quietSetting, keepThemeNearPaper } = await fresh.load<typeof settings>('/src/hooks/settings.ts');
    keepThemeNearPaper();
    return { paper: paperSetting.get(), theme: themeSetting.get(), storedTheme: storage.getItem('lectrice.theme'), quiet: quietSetting.get(), ...pageShape() };
  } finally {
    await fresh.close();
  }
};

test('whoever has only the old theme gets the paper that looks like it, and an unknown value costs only itself', async () => {
  for (const theme of ['system', 'light', 'dark']) assert.equal((await startWith({ theme })).paper, theme);
  assert.deepEqual(await startWith({}), { paper: 'system', theme: 'system', storedTheme: null, quiet: 'off', ...USUAL });
  assert.deepEqual(await startWith({ theme: 'dark', paper: 'pink', letters: 'gothic', lines: 'wide', spacing: '', width: 'narrow', quiet: 'on' }), { paper: 'dark', theme: 'dark', storedTheme: 'dark', quiet: 'on', letters: 'usual', lines: 'wide', spacing: 'usual', width: 'narrow' });
  assert.deepEqual(await startWith({ theme: 'light', paper: 'strongDark' }), { paper: 'strongDark', theme: 'dark', storedTheme: 'dark', quiet: 'off', ...USUAL }, 'the paper counts');
});

test('the theme that is stored is always the nearest one', () => {
  for (const { id, theme, storedTheme } of shared.papers.values) {
    changePageLook({ paper: id });
    assert.deepEqual([settings.themeSetting.get(), look.backupThemeOf(id)], [storedTheme, theme], id);
    assert.equal(storage.getItem('lectrice.theme') ?? 'system', storedTheme);
  }
});

test('the script in the head shows the same paper as the app, also with storage blocked', async () => {
  const script = fileOf('public/theme.js');
  const run = (getItem: (key: string) => string | null, systemIsDark: boolean) => {
    const shown: Record<string, string> = {};
    const meta = { content: '' };
    runInNewContext(script, {
      localStorage: { getItem },
      matchMedia: () => ({ matches: systemIsDark }),
      document: { documentElement: { setAttribute: (name: string, value: string) => { shown[name] = value; } }, querySelector: () => meta },
    });
    assert.equal(meta.content, shown['data-theme']);
    return [shown['data-paper'], shown['data-theme']];
  };
  for (const paper of [undefined, ...look.PAPERS, 'pink', '', 'toString']) {
    for (const theme of [undefined, 'system', 'light', 'dark', 'black']) {
      const stored = { ...(paper === undefined ? {} : { paper }), ...(theme === undefined ? {} : { theme }) };
      const { paper: inUse } = await startWith(stored);
      for (const systemIsDark of [true, false]) {
        const expected = look.shownPaper(inUse, systemIsDark);
        assert.deepEqual(run((key) => (stored as Record<string, string>)[key.replace('lectrice.', '')] ?? null, systemIsDark), [expected, look.shownThemeOf(expected)], `${paper}, ${theme}, system dark ${systemIsDark}`);
      }
    }
  }
  assert.deepEqual(run(() => { throw new Error('blocked'); }, true), ['dark', 'dark']);
});

/** An element that takes notes of how often a look is written on it. */
const newElement = () => {
  const element = {
    dataset: {} as Record<string, string>,
    values: {} as Record<string, string>,
    switches: {} as Record<string, boolean>,
    written: 0,
    style: { setProperty: (name: string, value: string) => { element.values[name] = value; } },
    toggleAttribute: (name: string, on: boolean) => {
      element.switches[name] = on;
      if (name === 'data-narrow') element.written += 1;
    },
  };
  return element;
};
interface FakeFace { family: string; url: string; weight?: string; style?: string; sizeAdjust: string; }
/** The fonts the page has asked for, and the ones it has. */
const asked: FakeFace[] = [];
const inPage: FakeFace[] = [];
/** Work that waits for the voice. */
const rooms: (() => void)[] = [];
Object.assign(globalThis, {
  FontFace: class {
    constructor(family: string, url: string, more: object) { Object.assign(this, { family, url, ...more }); }
    load() {
      asked.push(this as unknown as FakeFace);
      return (this as unknown as FakeFace).url.includes('OpenDyslexic-Italic') ? Promise.reject(new Error('damaged')) : Promise.resolve(this);
    }
  },
});
Object.assign(document, { fonts: { add: (face: FakeFace) => { inPage.push(face); } } });

/** The root of a page whose appearance has been started. */
const startPage = () => {
  const root = newElement();
  let systemIsDark = false;
  let systemChanged = () => {};
  Object.assign(globalThis, { matchMedia: (query: string) => ({ matches: query.includes('dark') && systemIsDark, addEventListener: (_: string, listener: () => void) => { if (query.includes('dark')) systemChanged = listener; } }) });
  Object.assign(document, { documentElement: root });
  startAppearance((work) => { rooms.push(work); });
  const turnSystem = (isDark: boolean) => {
    systemIsDark = isDark;
    systemChanged();
  };
  return { root, turnSystem };
};

test('a ready page or a paper writes the look once, and only when something changes', () => {
  const { root, turnSystem } = startPage();
  assert.deepEqual([root.written, root.dataset], [1, { theme: 'light', paper: 'light' }]);
  turnSystem(true);
  assert.deepEqual([root.written, root.dataset], [2, { theme: 'dark', paper: 'dark' }]);
  turnSystem(false);
  root.written = 0;
  changePageLook(look.READY_PAGES.airy);
  assert.equal(root.written, 1);
  assert.deepEqual([root.values['--line-factor'], root.values['--letter-space'], root.values['--word-space'], root.values['--text-width']], ['1.1471', '0.03em', '0.1em', '26em']);
  changePageLook(look.READY_PAGES.airy);
  assert.equal(root.written, 1, 'nothing has changed');
  changePageLook({ paper: 'strongDark' });
  assert.deepEqual([root.written, root.dataset], [2, { theme: 'dark', paper: 'strongDark' }]);
  turnSystem(true);
  assert.equal(root.written, 2, 'a paper was chosen, and the window around the page follows it');
  settings.textSizeSetting.set(22);
  assert.equal(root.written, 3);
  settings.textSizeSetting.set(19);
  const section = newElement();
  writeLook(section as unknown as HTMLElement);
  assert.deepEqual([section.dataset, section.values], [root.dataset, root.values], 'a section says all the root says, or a change of the root would go through the whole book');
});

test('only the text of the heard book gets quiet, never the page around it', () => {
  const root = newElement();
  Object.assign(globalThis, { matchMedia: () => ({ matches: false }) });
  const isQuiet = (isHeard: boolean) => {
    const section = newElement();
    writeTextLook(section as unknown as HTMLElement, isHeard);
    assert.deepEqual([section.dataset, section.values], [root.dataset, root.values], 'and all the rest as ever');
    return section.switches['data-quiet'];
  };
  writeLook(root as unknown as HTMLElement);
  assert.deepEqual([isQuiet(true), isQuiet(false)], [false, false], 'off at first');
  changePageLook({ quiet: true });
  writeLook(root as unknown as HTMLElement);
  assert.deepEqual([isQuiet(true), isQuiet(false)], [true, false]);
  assert.deepEqual(Object.keys(root.switches), ['data-narrow']);
});

test('the fonts are fetched when other letters are chosen or offered, not before, and the text gets them when all are there', async (t) => {
  t.mock.method(console, 'error', () => {});
  const { root } = startPage();
  changePageLook({ lines: 'wide' });
  assert.deepEqual([asked.length, root.values['--text-letters']], [0, 'var(--serif)']);
  root.written = 0;
  changePageLook({ letters: 'dyslexic' });
  await prepareLetters();
  await new Promise((resolve) => { setImmediate(resolve); });
  assert.deepEqual([asked.length, inPage.length, rooms.length, root.values['--text-letters']], [8, 0, 1, 'var(--serif)'], 'the voice may need the page just now');
  let told = 0;
  t.after(lettersInPage.subscribe(() => { told += 1; }));
  assert.equal(lettersInPage.get(), false);
  rooms.forEach((work) => work());
  assert.deepEqual([lettersInPage.get(), told], [true, 1]);
  assert.deepEqual([inPage.length, root.written, root.values['--text-letters']], [7, 1, '"OpenDyslexic", var(--serif)'], 'one of them is damaged');
  for (const { font, size } of shared.letters) {
    if (font === null) continue;
    const faces = asked.filter(({ family }) => family === font);
    assert.deepEqual(faces.map(({ sizeAdjust, weight, style }) => [sizeAdjust, weight ?? 'normal', style ?? 'normal'].join(' ')), ['normal normal', 'normal italic', 'bold normal', 'bold italic'].map((kind) => `${size * 100}% ${kind}`));
    assert.deepEqual(faces.map(({ url }) => /-(\w+)\.\w+/.exec(url)?.[1]), ['Regular', 'Italic', 'Bold', 'BoldItalic']);
  }
});

test('a backup brings its paper, or the one that looks like its theme', () => {
  const { voiceSetting, speedSetting, readAloudSetting, textSizeSetting, paperSetting, lettersSetting, linesSetting, spacingSetting, widthSetting, quietSetting, stepBackSetting, stayAwakeSetting, letterKeysSetting, pausesSetting } = settings;
  const kept = { voice: voiceSetting, speed: speedSetting, readAloud: readAloudSetting, textSize: textSizeSetting, paper: paperSetting, letters: lettersSetting, lines: linesSetting, spacing: spacingSetting, width: widthSetting, quiet: quietSetting, stepBack: stepBackSetting, stayAwake: stayAwakeSetting, letterKeys: letterKeysSetting, pauses: pausesSetting };
  for (const { name, theme, page, paper } of shared.backupCases) {
    paperSetting.set('strong');
    applyBackup({ theme, page } as never, kept);
    assert.equal(paperSetting.get(), paper ?? 'strong', name);
  }
});

test('the fonts are the files their makers released, each with its licence beside it', () => {
  const RELEASED: Record<string, Record<string, string>> = {
    'atkinson-hyperlegible': {
      'AtkinsonHyperlegible-Regular.ttf': '7fb917c89019896d0b52ee84b7cbb3304c18cb90b19a62f5e32712bd23e97669',
      'AtkinsonHyperlegible-Italic.ttf': '021beda4d3c6edfc78872e436d74009f9a1bcb294331908fe5747c61d3dcc514',
      'AtkinsonHyperlegible-Bold.ttf': '5a3b0c8cc8ca545155150b4512a1fa248298df121c50d6557e651e61fbdab92f',
      'AtkinsonHyperlegible-BoldItalic.ttf': '7a46f1b0ef2f64b61065c1a6b5a11fcb9b019b44062d88ba121a083cc39e86bf',
    },
    opendyslexic: {
      'OpenDyslexic-Regular.otf': '32f5840fb2bf844bdabafe372591ddfb9286e98117f5b21950aaf54ea856919a',
      'OpenDyslexic-Italic.otf': 'dfa0185bb0d47cb76cb5d082531822d0dca03152f5b6ec6c9f6e3f8d00b71782',
      'OpenDyslexic-Bold.otf': '5d690ea4c87ccb0d5d5d81487826a395e9b20a6c1d606f1f262c060d2bef4f03',
      'OpenDyslexic-BoldItalic.otf': '95894a308f534d152ce96fb764caddded0d56a82d67d4686eb1fb900368228ee',
    },
  };
  for (const [folder, files] of Object.entries(RELEASED)) {
    const at = new URL(`../src/assets/fonts/${folder}/`, import.meta.url);
    assert.deepEqual(readdirSync(at).sort(), [...Object.keys(files), 'OFL.txt'].sort());
    for (const [name, sum] of Object.entries(files)) assert.equal(createHash('sha256').update(readFileSync(new URL(name, at))).digest('hex'), sum, name);
    assert.match(readFileSync(new URL('OFL.txt', at), 'utf8'), /SIL OPEN FONT LICENSE Version 1\.1/);
  }
});
