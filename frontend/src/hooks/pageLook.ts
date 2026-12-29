import type { PageLook } from '../utils/pageLook';
import { asOneLook } from './appearance';
import { lettersSetting, linesSetting, paperSetting, quietSetting, spacingSetting, widthSetting } from './settings';
import { useStoredSetting } from './storedSetting';

/** All of it but the text size (`textSizeSetting`). */
export const usePageLook = (): PageLook => {
  const [paper] = useStoredSetting(paperSetting);
  const [letters] = useStoredSetting(lettersSetting);
  const [lines] = useStoredSetting(linesSetting);
  const [spacing] = useStoredSetting(spacingSetting);
  const [width] = useStoredSetting(widthSetting);
  const [quiet] = useStoredSetting(quietSetting);
  return { paper, letters, lines, spacing, width, quiet: quiet === 'on' };
};

/** One thing (`{ lines: 'wide' }`) or a ready page (`READY_PAGES.airy`). What is left out stays. */
export const changePageLook = ({ paper, letters, lines, spacing, width, quiet }: Partial<PageLook>): void => asOneLook(() => {
  if (paper !== undefined) paperSetting.set(paper);
  if (letters !== undefined) lettersSetting.set(letters);
  if (lines !== undefined) linesSetting.set(lines);
  if (spacing !== undefined) spacingSetting.set(spacing);
  if (width !== undefined) widthSetting.set(width);
  if (quiet !== undefined) quietSetting.set(quiet ? 'on' : 'off');
});
