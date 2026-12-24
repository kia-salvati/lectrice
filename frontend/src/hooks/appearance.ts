import { keepPlaceWhile } from '../utils/keepPlace';
import { textSizeCss } from '../utils/textSize';
import { shownTheme } from '../utils/theme';
import { textSizeSetting, themeSetting } from './settings';

const DARK_QUERY = '(prefers-color-scheme: dark)';

/** Theme and text size are two values on the page's root that the stylesheets read; no component has to be drawn again for them. */
export const startAppearance = (): void => {
  const root = document.documentElement;
  const systemDark = window.matchMedia(DARK_QUERY);
  const applyTheme = () => {
    const shown = shownTheme(themeSetting.get(), systemDark.matches);
    root.dataset.theme = shown;
    document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]')?.setAttribute('content', shown);
  };
  const applyTextSize = () => root.style.setProperty('--text-size', textSizeCss(textSizeSetting.get()));

  applyTheme();
  applyTextSize();
  themeSetting.subscribe(applyTheme);
  systemDark.addEventListener('change', applyTheme);
  textSizeSetting.subscribe(() => keepPlaceWhile(applyTextSize));
};
