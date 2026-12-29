import { useCallback, useRef, useState } from 'react';
import { asOneLook } from '../../hooks/appearance';
import { backupSavedAtSetting, letterKeysSetting, lettersSetting, linesSetting, paperSetting, pausesSetting, quietSetting, readAloudSetting, spacingSetting, speedSetting, stayAwakeSetting, stepBackSetting, textSizeSetting, voiceSetting, widthSetting } from '../../hooks/settings';
import { correctionsRestored } from '../../hooks/corrections';
import { useStoredSetting } from '../../hooks/storedSetting';
import type { DocumentId } from '../../types/document';
import { applyBackup, toBackup } from '../../utils/backupSettings';
import type { SettingsToKeep } from '../../utils/backupSettings';
import { hasDesktopErrorName } from '../commands/errors';
import type { BackupSummary, DesktopCommands, RestoreReport, SavedBackup } from '../commands/types';
import { backupProblem } from '../utils/backupText';
import type { BackupAction } from '../utils/backupText';
import type { ReportCommandError } from './useCommandErrors';

const KEPT: SettingsToKeep = {
  voice: voiceSetting, speed: speedSetting, readAloud: readAloudSetting, textSize: textSizeSetting,
  paper: paperSetting, letters: lettersSetting, lines: linesSetting, spacing: spacingSetting, width: widthSetting, quiet: quietSetting,
  stepBack: stepBackSetting, stayAwake: stayAwakeSetting, letterKeys: letterKeysSetting, pauses: pausesSetting,
};

/** For the log, and for the toast that tells about a failure when the page is gone. */
const FAILED: Record<BackupAction, { command: string; title: string }> = {
  save: { command: 'backup_save', title: "Couldn't save the backup" },
  open: { command: 'backup_open', title: "Couldn't open the backup" },
  restore: { command: 'backup_restore', title: "Couldn't restore the backup" },
  forgetWaiting: { command: 'backup_forget_waiting', title: "Couldn't forget the waiting books" },
};

export type BackupStep =
  | { kind: 'idle' }
  /** A system dialog is open, or something is being written or read. */
  | { kind: 'busy' }
  | { kind: 'saved'; backup: SavedBackup }
  | { kind: 'asking' | 'restoring'; token: string; summary: BackupSummary }
  /** `openBooks`: how many were named as open. */
  | { kind: 'restored'; report: RestoreReport; openBooks: number };

export interface Backup {
  step: BackupStep;
  /** Why the last try didn't work, and what to do. */
  problem: string | null;
  /** ISO 8601; null: never on this computer. */
  savedAt: string | null;
  save: () => void;
  open: () => void;
  restore: (withSettings: boolean) => void;
  /** Deletes what waits for a PDF, for good. The page has asked before. */
  forgetWaiting: () => void;
  /** The question or the report is closed. */
  close: () => void;
  /** The Backup page is on the screen, until the returned function is called. An open question goes with the page, as if it were cancelled. */
  show: () => () => void;
}

interface UseBackupArgs {
  commands: DesktopCommands;
  /** The book that is heard and the one on the screen, each once, asked at the moment of a restore: it leaves their places alone. */
  openBooks: () => readonly DocumentId[];
  report: ReportCommandError;
  /** Books here may have other places, bookmarks and names now. */
  onBooksChanged: () => void;
}

const IDLE: BackupStep = { kind: 'idle' };

/** Saving and restoring a backup. The shell owns the file; the page gives and takes the settings. */
export const useBackup = ({ commands, openBooks, report, onBooksChanged }: UseBackupArgs): Backup => {
  const [step, setStep] = useState<BackupStep>(IDLE);
  const [problem, setProblem] = useState<string | null>(null);
  const [savedAt, setSavedAt] = useStoredSetting(backupSavedAtSetting);
  const isShownRef = useRef(false);
  /** The backup the open question is about. */
  const askedRef = useRef<string | null>(null);

  const discard = useCallback((token: string) => {
    commands.backupDiscard(token).catch((cause: unknown) => console.warn('Desktop command backup_discard failed', cause));
  }, [commands]);

  const start = (next: BackupStep) => {
    setStep(next);
    setProblem(null);
  };
  const ask = (token: string, summary: BackupSummary) => {
    askedRef.current = token;
    setStep({ kind: 'asking', token, summary });
  };
  const fail = (action: BackupAction, cause: unknown) => {
    const { command, title } = FAILED[action];
    if (!isShownRef.current) {
      report(command, title)(cause);
      return;
    }
    console.error(`Desktop command ${command} failed`, cause);
    setProblem(backupProblem(action, cause));
  };

  const save = () => {
    if (step.kind === 'busy') return;
    start({ kind: 'busy' });
    commands.backupSave(toBackup(KEPT)).then((saved) => {
      if (saved !== null) setSavedAt(saved.savedAt);
      setStep(saved !== null && isShownRef.current ? { kind: 'saved', backup: saved } : IDLE);
    }).catch((cause: unknown) => {
      setStep(IDLE);
      fail('save', cause);
    });
  };

  const open = () => {
    if (step.kind === 'busy') return;
    start({ kind: 'busy' });
    commands.backupOpen().then((opened) => {
      if (opened !== null && isShownRef.current) {
        ask(opened.token, opened.summary);
        return;
      }
      if (opened !== null) discard(opened.token);
      setStep(IDLE);
    }).catch((cause: unknown) => {
      setStep(IDLE);
      fail('open', cause);
    });
  };

  const restore = (withSettings: boolean) => {
    if (step.kind !== 'asking') return;
    const { token, summary } = step;
    askedRef.current = null;
    start({ kind: 'restoring', token, summary });
    const open = openBooks();
    commands.backupRestore({ token, withSettings, openBooks: open }).then((result) => {
      const { settings } = result;
      if (settings !== null) asOneLook(() => applyBackup(settings, KEPT));
      setStep({ kind: 'restored', report: result, openBooks: open.length });
    }).catch((cause: unknown) => {
      const isTokenGood = !hasDesktopErrorName(cause, 'FileUnreadable');
      if (isTokenGood && isShownRef.current) {
        ask(token, summary);
      } else {
        if (isTokenGood) discard(token);
        setStep(IDLE);
      }
      fail('restore', cause);
      // A restore that fails half-way has changed some books already.
    }).finally(() => {
      // The shell takes over the switches of "Words from Lectrice" itself.
      if (withSettings) correctionsRestored();
      onBooksChanged();
    });
  };

  const forgetWaiting = () => {
    if (step.kind === 'busy') return;
    start({ kind: 'busy' });
    commands.backupForgetWaiting()
      .catch((cause: unknown) => fail('forgetWaiting', cause))
      .finally(() => {
        setStep(IDLE);
        onBooksChanged();
      });
  };

  const close = () => {
    if (step.kind === 'restoring') return;
    if (step.kind === 'asking') discard(step.token);
    askedRef.current = null;
    start(IDLE);
  };

  const show = useCallback(() => {
    isShownRef.current = true;
    return () => {
      isShownRef.current = false;
      if (askedRef.current !== null) discard(askedRef.current);
      askedRef.current = null;
      // What is under way goes on, and a report waits until it has been seen.
      setStep((now) => (now.kind === 'asking' || now.kind === 'saved' ? IDLE : now));
      setProblem(null);
    };
  }, [discard]);

  return { step, problem, savedAt, save, open, restore, forgetWaiting, close, show };
};
