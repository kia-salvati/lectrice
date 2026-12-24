import { parseReadAloud } from '../utils/readAloud';
import { parseSpeedPercent } from '../utils/speed';
import { parseTextSize } from '../utils/textSize';
import { THEME_STORAGE_KEY, parseTheme } from '../utils/theme';
import { createStoredSetting } from './storedSetting';

type Switch = 'on' | 'off';

const parseSwitch = (stored: string | null): Switch => (stored === 'off' ? 'off' : 'on');

/** The voice picked last, for every book; null until one is picked. It stays also while the model in use lacks it (`voiceToUse`). */
export const voiceSetting = createStoredSetting<string | null>('lectrice.voice', (stored) => stored || null);
/** What is read besides the text. */
export const readAloudSetting = createStoredSetting('lectrice.readAloud', parseReadAloud, JSON.stringify);
/** For every book, in whole percent. */
export const speedSetting = createStoredSetting('lectrice.speed', parseSpeedPercent);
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
export const themeSetting = createStoredSetting(THEME_STORAGE_KEY, parseTheme);
