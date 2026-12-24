export const THEMES = ['system', 'light', 'dark'] as const;
export type Theme = (typeof THEMES)[number];
export type ShownTheme = Exclude<Theme, 'system'>;

export const THEME_STORAGE_KEY = 'lectrice.theme';

export const parseTheme = (stored: string | null): Theme => THEMES.find((theme) => theme === stored) ?? 'system';

/** `public/theme.js` makes the same choice before the first paint. */
export const shownTheme = (theme: Theme, systemIsDark: boolean): ShownTheme => {
  if (theme === 'system') return systemIsDark ? 'dark' : 'light';
  return theme;
};
