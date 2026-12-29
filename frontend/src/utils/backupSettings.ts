import type { StoredSetting } from '../hooks/storedSetting.ts';
import type { ReadAloud } from '../types/document.ts';
import { LETTERS, LINES, PAPERS, SPACINGS, WIDTHS, backupThemeOf, oneOf } from './pageLook.ts';
import type { PageLook, PageShape, Paper } from './pageLook.ts';
import { knownPauseStyle } from './pauses.ts';
import { toSpeedStep } from './speed.ts';
import { toTextSize } from './textSize.ts';
import type { Theme } from './theme.ts';
import type { PauseStyle } from './timeLeft.ts';

/** The settings a backup holds. A device leaves out what it doesn't have. */
export interface BackupSettings {
  voiceId?: string;
  speedPercent?: number;
  readSkipped?: boolean;
  readFootnotes?: boolean;
  /** In px. */
  textSize?: number;
  /** All that a version before 0.6 knows of the paper. It counts only where `page.paper` is missing. */
  theme?: Theme | 'black';
  /** What a phone says about its screen isn't kept here. */
  page?: Partial<PageLook>;
  stepBack?: boolean;
  /** A playing book keeps the computer awake (the desktop's own, like the next one). */
  stayAwake?: boolean;
  /** Keys of one letter work. */
  letterKeys?: boolean;
  pauses?: PauseStyle;
}

type OnOff = StoredSetting<'on' | 'off'>;

/** The page's own settings that go into a backup. */
export interface SettingsToKeep {
  voice: StoredSetting<string | null>;
  speed: StoredSetting<number>;
  readAloud: StoredSetting<ReadAloud>;
  textSize: StoredSetting<number>;
  paper: StoredSetting<Paper>;
  letters: StoredSetting<PageShape['letters']>;
  lines: StoredSetting<PageShape['lines']>;
  spacing: StoredSetting<PageShape['spacing']>;
  width: StoredSetting<PageShape['width']>;
  quiet: OnOff;
  stepBack: OnOff;
  stayAwake: OnOff;
  letterKeys: OnOff;
  pauses: StoredSetting<PauseStyle>;
}

export const toBackup = ({ voice, speed, readAloud, textSize, paper, letters, lines, spacing, width, quiet, stepBack, stayAwake, letterKeys, pauses }: SettingsToKeep): BackupSettings => {
  const voiceId = voice.get();
  const { skippedBlocks, footnotes } = readAloud.get();
  return {
    // No voice was picked yet: the other device keeps its own.
    ...(voiceId === null ? {} : { voiceId }),
    speedPercent: speed.get(),
    readSkipped: skippedBlocks,
    readFootnotes: footnotes,
    textSize: textSize.get(),
    theme: backupThemeOf(paper.get()),
    page: { paper: paper.get(), letters: letters.get(), lines: lines.get(), spacing: spacing.get(), width: width.get(), quiet: quiet.get() === 'on' },
    stepBack: stepBack.get() === 'on',
    stayAwake: stayAwake.get() === 'on',
    letterKeys: letterKeys.get() === 'on',
    pauses: pauses.get(),
  };
};

const isBoolean = (value: unknown): value is boolean => typeof value === 'boolean';
const setSwitch = (setting: OnOff, value: unknown): void => {
  if (isBoolean(value)) setting.set(value ? 'on' : 'off');
};
/** A value that isn't in the list leaves the setting alone. */
const setOneOf = <Name extends string>(setting: StoredSetting<Name>, names: readonly Name[], ...values: readonly unknown[]): void => {
  const [known] = values.flatMap((value) => oneOf(names, value) ?? []);
  if (known !== undefined) setting.set(known);
};

/**
 * Puts a backup's settings to use, at once and for the next start. They come from a file, so each is checked here, too; one that is
 * missing or makes no sense stays as it is. A voice the model in use lacks is kept for a model that has it (`voiceToUse`).
 */
export const applyBackup = (from: BackupSettings, { voice, speed, readAloud, textSize, paper, letters, lines, spacing, width, quiet, stepBack, stayAwake, letterKeys, pauses }: SettingsToKeep): void => {
  if (typeof from.voiceId === 'string' && from.voiceId !== '') voice.set(from.voiceId);
  if (Number.isFinite(from.speedPercent)) speed.set(toSpeedStep(Number(from.speedPercent)));
  const now = readAloud.get();
  readAloud.set({
    skippedBlocks: isBoolean(from.readSkipped) ? from.readSkipped : now.skippedBlocks,
    footnotes: isBoolean(from.readFootnotes) ? from.readFootnotes : now.footnotes,
  });
  if (Number.isFinite(from.textSize)) textSize.set(toTextSize(Number(from.textSize)));
  // Each theme has the name of the paper that looks like it.
  setOneOf(paper, PAPERS, from.page?.paper, from.theme);
  setOneOf(letters, LETTERS, from.page?.letters);
  setOneOf(lines, LINES, from.page?.lines);
  setOneOf(spacing, SPACINGS, from.page?.spacing);
  setOneOf(width, WIDTHS, from.page?.width);
  setSwitch(quiet, from.page?.quiet);
  setSwitch(stepBack, from.stepBack);
  setSwitch(stayAwake, from.stayAwake);
  setSwitch(letterKeys, from.letterKeys);
  pauses.set(knownPauseStyle(from.pauses) ?? pauses.get());
};
