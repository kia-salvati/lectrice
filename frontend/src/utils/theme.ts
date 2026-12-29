/** What the versions before 0.6 know of the paper (`pageLook.ts`), and what the window around the page follows. */
export const THEMES = ['system', 'light', 'dark'] as const;
export type Theme = (typeof THEMES)[number];
export type ShownTheme = Exclude<Theme, 'system'>;

export const parseTheme = (stored: string | null): Theme => THEMES.find((theme) => theme === stored) ?? 'system';
