import type { ShownTheme, Theme } from './theme.ts';

/** How the page of a book looks. The names are the ones in a backup and in the phone app, the usual one first (`shared-cases/page-look.json`). */
export const PAPERS = ['system', 'light', 'cream', 'dark', 'black', 'strong', 'strongDark'] as const;
export const LETTERS = ['usual', 'clear', 'dyslexic'] as const;
export const LINES = ['usual', 'wide', 'wider'] as const;
export const SPACINGS = ['usual', 'wide', 'wider'] as const;
export const WIDTHS = ['usual', 'narrow', 'wide'] as const;
export type Paper = (typeof PAPERS)[number];
export type Letters = (typeof LETTERS)[number];
export type Lines = (typeof LINES)[number];
export type Spacing = (typeof SPACINGS)[number];
export type Width = (typeof WIDTHS)[number];
export type ShownPaper = Exclude<Paper, 'system'>;

/** The four that a ready page sets. */
export interface PageShape { letters: Letters; lines: Lines; spacing: Spacing; width: Width; }
export interface PageLook extends PageShape {
  paper: Paper;
  /** The paragraphs that aren't read are paler. */
  quiet: boolean;
}

/** For values from outside: undefined for one that isn't in the list. */
export const oneOf = <Name extends string>(names: readonly Name[], value: unknown): Name | undefined => names.find((name) => name === value);

export const READY_PAGES = {
  usual: { letters: 'usual', lines: 'usual', spacing: 'usual', width: 'usual' },
  airy: { letters: 'usual', lines: 'wide', spacing: 'wide', width: 'narrow' },
  clearLetters: { letters: 'clear', lines: 'wide', spacing: 'usual', width: 'usual' },
} as const satisfies Record<string, PageShape>;
export type ReadyPage = keyof typeof READY_PAGES;
export const READY_PAGE_NAMES = Object.keys(READY_PAGES) as ReadyPage[];

/** Null when single things were changed. */
export const readyPageOf = (look: PageShape): ReadyPage | null => READY_PAGE_NAMES.find((name) => {
  const { letters, lines, spacing, width } = READY_PAGES[name];
  return look.letters === letters && look.lines === lines && look.spacing === spacing && look.width === width;
}) ?? null;

/** What the versions before 0.6 know: the nearest theme. In a backup it can be the phone's "black". */
export const backupThemeOf = (paper: Paper): Theme | 'black' => {
  switch (paper) {
    case 'cream':
    case 'strong': return 'light';
    case 'strongDark': return 'dark';
    default: return paper;
  }
};
export const themeOf = (paper: Paper): Theme => {
  const theme = backupThemeOf(paper);
  return theme === 'black' ? 'dark' : theme;
};

/** `public/theme.js` makes the same choice before the first paint. */
export const shownPaper = (paper: Paper, systemIsDark: boolean): ShownPaper => {
  if (paper === 'system') return systemIsDark ? 'dark' : 'light';
  return paper;
};
/** Where the colours come from that a paper doesn't set itself. */
export const shownThemeOf = (paper: ShownPaper): ShownTheme => (themeOf(paper) === 'dark' ? 'dark' : 'light');

/** Of a line of text, in letter sizes. */
const LINE_HEIGHT: Record<Lines, number> = { usual: 1.7, wide: 1.95, wider: 2.2 };
/** Added between letters and between words, in letter sizes. */
const ADDED_SPACE: Record<Spacing, { letters: number; words: number }> = { usual: { letters: 0, words: 0 }, wide: { letters: 0.03, words: 0.1 }, wider: { letters: 0.06, words: 0.2 } };
/** Of the longest line, in letter sizes. */
const TEXT_WIDTH: Record<Width, number> = { usual: 32, narrow: 26, wide: 40 };

interface Font {
  family: string;
  /** How large its letters are shown (`hooks/readingFonts.ts`). */
  size: number;
  /** Its lines are so much higher, reckoned from the size its letters are shown in. */
  lineHeight: number;
}
export const FONTS: Record<Exclude<Letters, 'usual'>, Font> = {
  clear: { family: 'Atkinson Hyperlegible', size: 1, lineHeight: 1 },
  dyslexic: { family: 'OpenDyslexic', size: 0.88, lineHeight: 1.15 },
};
const sizeOf = (letters: Letters): number => (letters === 'usual' ? 1 : FONTS[letters].size);

/** Of a line of the reading text, in text sizes. */
export const lineHeightOf = ({ letters, lines }: Pick<PageShape, 'letters' | 'lines'>): number => LINE_HEIGHT[lines] * (letters === 'usual' ? 1 : FONTS[letters].size * FONTS[letters].lineHeight);

/** Without the last digits of a sum like 0.03 × 0.88. */
const css = (value: number): string => String(Number(value.toFixed(4)));

/** The variables the stylesheets read. Always all of them: one that is missing on a part of the book would come from the page's root (`hooks/openText.ts`). */
export const shapeVariables = (shape: PageShape): Record<string, string> => {
  const { letters, spacing, width } = shape;
  // Signs that a font lacks come from the usual letters.
  const lettersOver = (usual: string) => (letters === 'usual' ? usual : `"${FONTS[letters].family}", ${usual}`);
  const em = (added: number) => `${css(added * sizeOf(letters))}em`;
  return {
    '--text-letters': lettersOver('var(--serif)'),
    '--aside-letters': lettersOver('var(--sans)'),
    '--line-factor': css(lineHeightOf(shape) / LINE_HEIGHT.usual),
    '--letter-space': em(ADDED_SPACE[spacing].letters),
    '--word-space': em(ADDED_SPACE[spacing].words),
    '--text-width': `${TEXT_WIDTH[width]}em`,
  };
};
