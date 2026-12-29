import { LETTERS, LINES, PAPERS, SPACINGS, WIDTHS, oneOf, themeOf } from '../utils/pageLook';
import type { PageShape, Paper } from '../utils/pageLook';
import { parsePauses } from '../utils/pauses';
import { parseReadAloud } from '../utils/readAloud';
import { parseSpeedPercent } from '../utils/speed';
import { parseTextSize } from '../utils/textSize';
import type { PauseStyle } from '../utils/timeLeft';
import { parseTheme } from '../utils/theme';
import { parseVolumePercent } from '../utils/volume';
import { createStoredSetting, useStoredSetting } from './storedSetting';

type Switch = 'on' | 'off';

const parseSwitch = (stored: string | null): Switch => (stored === 'off' ? 'off' : 'on');

/** The voice picked last, for every book; null until one is picked. It stays also while the model in use lacks it (`voiceToUse`). */
export const voiceSetting = createStoredSetting<string | null>('lectrice.voice', (stored) => stored || null);
/** What is read besides the text. */
export const readAloudSetting = createStoredSetting('lectrice.readAloud', parseReadAloud, JSON.stringify);
/** For every book, in whole percent. */
export const speedSetting = createStoredSetting('lectrice.speed', parseSpeedPercent);
/** In percent. For this computer's loudspeaker, so it stays out of the backup. */
export const volumeSetting = createStoredSetting('lectrice.volume', parseVolumePercent);
/** The pauses between sentences, for every book. */
export const pausesSetting = createStoredSetting('lectrice.pauses', parsePauses);
export const usePauses = (): PauseStyle => useStoredSetting(pausesSetting)[0];
/** In px, one of `TEXT_SIZES`. */
export const textSizeSetting = createStoredSetting('lectrice.textSize', parseTextSize);
/** Whether Play starts a sentence earlier after a long pause. */
export const stepBackSetting = createStoredSetting('lectrice.stepBack', parseSwitch);
/** Whether a playing book keeps the computer awake (desktop app, only while plugged in). */
export const stayAwakeSetting = createStoredSetting('lectrice.stayAwake', parseSwitch);
/** When this computer last saved a backup (ISO 8601); null: never. */
export const backupSavedAtSetting = createStoredSetting<string | null>('lectrice.backupSavedAt', (stored) => (stored !== null && !Number.isNaN(Date.parse(stored)) ? stored : null));
/** Keys of one letter or sign (`isSingleSign`). */
export const letterKeysSetting = createStoredSetting('lectrice.letterKeys', parseSwitch);
/** Never set by itself: it follows the paper, for the window around the page and for an older version that is started again. */
export const themeSetting = createStoredSetting('lectrice.theme', parseTheme);
/** Until one is picked, the paper that looks as the theme of the version before did. */
export const paperSetting = createStoredSetting<Paper>('lectrice.paper', (stored) => oneOf(PAPERS, stored) ?? themeSetting.get());
export const keepThemeNearPaper = (): void => themeSetting.set(themeOf(paperSetting.get()));
paperSetting.subscribe(keepThemeNearPaper);
export const lettersSetting = createStoredSetting('lectrice.letters', (stored) => oneOf(LETTERS, stored) ?? 'usual');
export const linesSetting = createStoredSetting('lectrice.lines', (stored) => oneOf(LINES, stored) ?? 'usual');
export const spacingSetting = createStoredSetting('lectrice.spacing', (stored) => oneOf(SPACINGS, stored) ?? 'usual');
export const widthSetting = createStoredSetting('lectrice.width', (stored) => oneOf(WIDTHS, stored) ?? 'usual');
export const pageShape = (): PageShape => ({ letters: lettersSetting.get(), lines: linesSetting.get(), spacing: spacingSetting.get(), width: widthSetting.get() });
/** Whether the paragraphs that aren't read are paler. */
export const quietSetting = createStoredSetting<Switch>('lectrice.quiet', (stored) => (stored === 'on' ? 'on' : 'off'));
