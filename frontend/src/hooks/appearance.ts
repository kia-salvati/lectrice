import { DARK_QUERY, NARROW_SCREEN_QUERY } from '../config/constants';
import { shapeVariables, shownPaper, shownThemeOf } from '../utils/pageLook';
import { textSizeCss } from '../utils/textSize';
import { changeText } from './openText';
import { loadReadingFonts } from './readingFonts';
import { keepThemeNearPaper, lettersSetting, linesSetting, pageShape, paperSetting, quietSetting, spacingSetting, textSizeSetting, widthSetting } from './settings';

/** Everything `currentLook` reads. */
const LOOK_SETTINGS = [paperSetting, textSizeSetting, lettersSetting, linesSetting, spacingSetting, widthSetting, quietSetting];

let hasFonts = false;
const fontListeners = new Set<() => void>();
/** Whether the other letters can be shown already, for the panel that offers them. */
export const lettersInPage = {
  get: (): boolean => hasFonts,
  subscribe: (listener: () => void) => {
    fontListeners.add(listener);
    return () => {
      fontListeners.delete(listener);
    };
  },
};

/** How the text looks: values that the stylesheets read, so no component has to be drawn again for them. A new one belongs in here, and its setting into `LOOK_SETTINGS`. */
const currentLook = () => {
  const paper = shownPaper(paperSetting.get(), window.matchMedia(DARK_QUERY).matches);
  return {
    paper,
    theme: shownThemeOf(paper),
    isNarrow: window.matchMedia(NARROW_SCREEN_QUERY).matches,
    /** Of the text of the heard book only (`writeTextLook`). */
    isQuiet: quietSetting.get() === 'on',
    variables: { '--text-size': textSizeCss(textSizeSetting.get()), ...shapeVariables(hasFonts ? pageShape() : { ...pageShape(), letters: 'usual' }) },
  };
};

/** On the page's root, for the app, and on each section of an open book, for itself (`openText.ts`). */
export const writeLook = (element: HTMLElement): void => {
  const { paper, theme, isNarrow, variables } = currentLook();
  element.dataset.theme = theme;
  element.dataset.paper = paper;
  Object.entries(variables).forEach(([name, value]) => element.style.setProperty(name, value));
  element.toggleAttribute('data-narrow', isNarrow);
};

/** On a section of an open book. Only there the paragraphs that aren't read can be paler, and only while this book is the one that is heard. */
export const writeTextLook = (section: HTMLElement, isHeard: boolean): void => {
  writeLook(section);
  section.toggleAttribute('data-quiet', isHeard && currentLook().isQuiet);
};

/** The open book became the one that is heard, or is it no longer. */
export const heardChanged = (): void => {
  if (quietSetting.get() === 'on') changeText(() => {});
};

/** What the page shows, to tell a real change. */
let shown = '';
let isHeld = false;
let isDue = false;
const lookChanged = (): void => {
  isDue = true;
  if (isHeld) return;
  isDue = false;
  const look = JSON.stringify(currentLook());
  // The system's theme is another one while a paper is chosen, also because the desktop app's window follows the paper.
  if (look === shown) return;
  shown = look;
  // The meta tag `color-scheme` keeps what `public/theme.js` wrote: only the stylesheets count by now, and WebKit styles the whole book again whenever it is written.
  changeText(() => writeLook(document.documentElement));
};

/** Several settings of the look change together, so the text is laid out once. */
export const asOneLook = (change: () => void): void => {
  if (isHeld) {
    change();
    return;
  }
  isHeld = true;
  try {
    change();
  } finally {
    isHeld = false;
    if (isDue) lookChanged();
  }
};

/** Does work that has WebKit lay out all of an open book in one piece (`player/voiceRoom.ts`). */
type WhenThereIsRoom = (work: () => void, longestWaitMs: number) => void;
let whenThereIsRoom: WhenThereIsRoom = (work) => work();
/** For letters somebody has chosen and waits for. */
const LONGEST_WAIT_FOR_FONTS_MS = 10_000;
let areFontsAskedFor = false;

/**
 * Fetches the fonts for the letters that aren't the usual ones. For the panel that offers them, when it opens: then they are there when one is
 * chosen. Not at the start for everybody: once the page has a font of its own, WebKit lays out all of an open book in one piece whenever
 * the window's theme changes, whether that font is used or not. All of them together, because that happens for each one that is added, too.
 */
export const prepareLetters = async (): Promise<void> => {
  if (areFontsAskedFor) return;
  areFontsAskedFor = true;
  const faces = await loadReadingFonts();
  whenThereIsRoom(() => {
    faces.forEach((face) => document.fonts.add(face));
    hasFonts = true;
    lookChanged();
    fontListeners.forEach((listener) => listener());
  }, LONGEST_WAIT_FOR_FONTS_MS);
};
const prepareChosenLetters = (): void => {
  if (lettersSetting.get() !== 'usual') void prepareLetters();
};

export const startAppearance = (whenVoiceHasRoom: WhenThereIsRoom): void => {
  whenThereIsRoom = whenVoiceHasRoom;
  keepThemeNearPaper();
  lookChanged();
  prepareChosenLetters();
  lettersSetting.subscribe(prepareChosenLetters);
  LOOK_SETTINGS.forEach((setting) => setting.subscribe(lookChanged));
  [DARK_QUERY, NARROW_SCREEN_QUERY].forEach((query) => window.matchMedia(query).addEventListener('change', lookChanged));
};
