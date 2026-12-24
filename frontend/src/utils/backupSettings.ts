import type { StoredSetting } from '../hooks/storedSetting.ts';
import type { ReadAloud } from '../types/document.ts';
import { toSpeedStep } from './speed.ts';
import { toTextSize } from './textSize.ts';
import { THEMES } from './theme.ts';
import type { Theme } from './theme.ts';

/** The settings a backup holds. A device leaves out what it doesn't have. */
export interface BackupSettings {
  voiceId?: string;
  speedPercent?: number;
  readSkipped?: boolean;
  readFootnotes?: boolean;
  /** In px. */
  textSize?: number;
  /** "black" is the phone's own. */
  theme?: Theme | 'black';
  stepBack?: boolean;
  /** A playing book keeps the computer awake (the desktop's own, like the next one). */
  stayAwake?: boolean;
  /** Keys of one letter work. */
  letterKeys?: boolean;
}

type OnOff = StoredSetting<'on' | 'off'>;

/** The page's own settings that go into a backup. */
export interface SettingsToKeep {
  voice: StoredSetting<string | null>;
  speed: StoredSetting<number>;
  readAloud: StoredSetting<ReadAloud>;
  textSize: StoredSetting<number>;
  theme: StoredSetting<Theme>;
  stepBack: OnOff;
  stayAwake: OnOff;
  letterKeys: OnOff;
}

export const toBackup = ({ voice, speed, readAloud, textSize, theme, stepBack, stayAwake, letterKeys }: SettingsToKeep): BackupSettings => {
  const voiceId = voice.get();
  const { skippedBlocks, footnotes } = readAloud.get();
  return {
    // No voice was picked yet: the other device keeps its own.
    ...(voiceId === null ? {} : { voiceId }),
    speedPercent: speed.get(),
    readSkipped: skippedBlocks,
    readFootnotes: footnotes,
    textSize: textSize.get(),
    theme: theme.get(),
    stepBack: stepBack.get() === 'on',
    stayAwake: stayAwake.get() === 'on',
    letterKeys: letterKeys.get() === 'on',
  };
};

const isBoolean = (value: unknown): value is boolean => typeof value === 'boolean';
const setSwitch = (setting: OnOff, value: unknown): void => {
  if (isBoolean(value)) setting.set(value ? 'on' : 'off');
};
const themeHere = (theme: unknown): Theme | undefined => (theme === 'black' ? 'dark' : THEMES.find((known) => known === theme));

/**
 * Puts a backup's settings to use, at once and for the next start. They come from a file, so each is checked here, too; one that is
 * missing or makes no sense stays as it is. A voice the model in use lacks is kept for a model that has it (`voiceToUse`).
 */
export const applyBackup = (from: BackupSettings, { voice, speed, readAloud, textSize, theme, stepBack, stayAwake, letterKeys }: SettingsToKeep): void => {
  if (typeof from.voiceId === 'string' && from.voiceId !== '') voice.set(from.voiceId);
  if (Number.isFinite(from.speedPercent)) speed.set(toSpeedStep(Number(from.speedPercent)));
  const now = readAloud.get();
  readAloud.set({
    skippedBlocks: isBoolean(from.readSkipped) ? from.readSkipped : now.skippedBlocks,
    footnotes: isBoolean(from.readFootnotes) ? from.readFootnotes : now.footnotes,
  });
  if (Number.isFinite(from.textSize)) textSize.set(toTextSize(Number(from.textSize)));
  theme.set(themeHere(from.theme) ?? theme.get());
  setSwitch(stepBack, from.stepBack);
  setSwitch(stayAwake, from.stayAwake);
  setSwitch(letterKeys, from.letterKeys);
};
