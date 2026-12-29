import type { ReadAloud } from '../../../types/document';
import { useState } from 'react';
import { CheckIcon } from '../../../components/icons/icons';
import { NoticeBox } from '../../../components/NoticeBox/NoticeBox';
import controls from '../../../styles/controls.module.css';
import type { ExportUnavailableReason } from '../../commands/types';
import { FFMPEG_INSTALL_COMMANDS } from '../../config';
import desktop from '../../styles/controls.module.css';
import { exportChoicesText, noSpaceText } from '../../utils/exportPhase';
import type { DesktopExportPhase } from '../../utils/exportPhase';
import type { DiskSpace } from '../../../types/errors';
import { formatCount } from '../../../utils/numbers';
import { folderNameOf, formatMb, percentOf } from '../../utils/format';
import { CommandRow } from '../CommandRow/CommandRow';
import { ConfirmDialog } from '../ConfirmDialog/ConfirmDialog';
import { PathText } from '../PathText/PathText';
import { ProgressBar } from '../ProgressBar/ProgressBar';
import styles from './DesktopExportPanel.module.css';

export interface DesktopExportPanelProps {
  phase: DesktopExportPhase;
  /** Why the exporter is missing, in the `unavailable` phase. */
  unavailableReason: ExportUnavailableReason | null;
  /** "Check again" is running. */
  isCheckingExporter: boolean;
  onCheckAgain: () => void;
  /** The next export: its voice, model and what it reads besides the text. */
  voiceName: string;
  modelName: string;
  readAloud: ReadAloud;
  /** Length of the audio: "8 h 10 min"; empty when it isn't known. */
  durationText: string;
  /** The finished (or latest) job. */
  fileVoiceName: string;
  fileBytes: number | null;
  sentencesDone: number;
  sentencesTotal: number;
  /** Why the export paused by itself (`pauseReasonText`). */
  pauseReason: string | null;
  /** What the finished file lacks (`unreadText`). */
  unreadText: string | null;
  timeLeftText: string | null;
  /** About the computer's sleep, while the export runs; null when there is nothing to say. */
  awakeText: string | null;
  /** Where the file went after "Save as…". */
  savedPath: string | null;
  /** The failed move was refused for lack of space on the target drive. */
  saveFailedStorageFull: boolean;
  /** What the refused start needed and what was free, in the `noSpace` phase; null when the sizes aren't known. */
  missingSpace: DiskSpace | null;
  /** Why the last thing asked for didn't happen. */
  errorMessage: string | null;
  /** The speech engine is ready. */
  canStart: boolean;
  /** Start, Try again, Start again and Export again. */
  onStart: () => void;
  onPause: () => void;
  /** Goes on with a paused export, in its own voice. */
  onContinue: () => void;
  onCancel: () => void;
  onSaveAs: () => void;
  onReveal: () => void;
}

const SAVE_AS_HELP = 'Moves the file out of Lectrice to a folder you pick, such as Music.';

const PauseButton = ({ onPause }: Pick<DesktopExportPanelProps, 'onPause'>) => <button type="button" className={controls.button} onClick={onPause}>Pause</button>;
const CancelButton = ({ onAsk }: { onAsk: () => void }) => <button type="button" className={desktop.textButton} onClick={onAsk}>Cancel export</button>;
const ExportAgainButton = ({ onStart }: Pick<DesktopExportPanelProps, 'onStart'>) => <button type="button" className={desktop.textButton} onClick={onStart}>Export again</button>;
const Ok = ({ children }: { children: React.ReactNode }) => <span className={desktop.ok}><CheckIcon /><span>{children}</span></span>;

const IdleControls = (props: DesktopExportPanelProps) => (
  <>
    <p>One M4B file with chapter marks. Plays in any audiobook app.</p>
    <p className={styles.help}>{exportChoicesText(props)}</p>
    <p className={styles.help}>It runs while you read, slower while you listen, and goes on after a restart of Lectrice.</p>
    <div className={desktop.actions}>
      <button type="button" className={controls.button} disabled={!props.canStart} onClick={props.onStart}>{props.canStart ? 'Export whole book (M4B)' : 'Needs the speech engine'}</button>
    </div>
  </>
);

/** "Exporting · 41 %" and what is left over the bar; `timeLeftText` only while the export moves. A few lines, so that the whole panel fits the window. */
const ExportProgress = ({ label, timeLeftText, sentencesDone, sentencesTotal }: { label: string; timeLeftText: string | null } & Pick<DesktopExportPanelProps, 'sentencesDone' | 'sentencesTotal'>) => {
  const percent = percentOf(sentencesDone, sentencesTotal);
  return (
    <>
      <p className={styles.progress}><b>{label} · {percent} %</b><span className={styles.help}>{timeLeftText}</span></p>
      <ProgressBar percent={percent} valueText={`${formatCount(sentencesDone)} of ${formatCount(sentencesTotal)} sentences`} label="Export progress" />
    </>
  );
};

const FfmpegHelp = ({ heading, text, isChecking, onCheckAgain }: { heading: string; text: string; isChecking: boolean; onCheckAgain: () => void }) => (
  <NoticeBox kind="info">
    <p><b>{heading}</b></p>
    <p>{text}</p>
    {FFMPEG_INSTALL_COMMANDS.map((item) => <CommandRow key={item.label} label={item.label} command={item.command} />)}
    <p className={desktop.muted}>Other Linux: install “ffmpeg” with your package manager.</p>
    <div className={desktop.actions}><button type="button" className={controls.button} disabled={isChecking} onClick={onCheckAgain}>{isChecking ? 'Checking…' : 'Check again'}</button></div>
  </NoticeBox>
);

const UNAVAILABLE: Record<ExportUnavailableReason, (props: DesktopExportPanelProps) => React.ReactNode> = {
  ffmpegMissing: (props) => <FfmpegHelp heading="Exporting needs FFmpeg" text="Lectrice uses the free FFmpeg program to make the audiobook file. Install it, then check again." isChecking={props.isCheckingExporter} onCheckAgain={props.onCheckAgain} />,
  ffmpegCannotMakeM4b: (props) => <FfmpegHelp heading="Your FFmpeg can't make M4B files" text="It's missing the AAC encoder or the M4B format. Install your distribution's standard ffmpeg package, then check again." isChecking={props.isCheckingExporter} onCheckAgain={props.onCheckAgain} />,
  bundledFfmpegMissing: () => <NoticeBox kind="error"><p>Exporting isn't available: part of Lectrice is missing. Reinstall Lectrice to fix it.</p></NoticeBox>,
};

const PHASE_VIEW: Record<DesktopExportPhase, (props: DesktopExportPanelProps, askCancel: () => void) => React.ReactNode> = {
  unavailable: (props) => (props.unavailableReason === null ? null : UNAVAILABLE[props.unavailableReason](props)),
  idle: (props) => <IdleControls {...props} />,
  cancelled: (props) => <><p>Export cancelled.</p><IdleControls {...props} /></>,
  starting: () => <div className={desktop.actions}><button type="button" className={controls.button} disabled>Starting export…</button></div>,
  queued: (props, askCancel) => <><p>Waiting to start…</p><ProgressBar percent={null} label="Export progress" /><div className={desktop.actions}><PauseButton onPause={props.onPause} /><CancelButton onAsk={askCancel} /></div></>,
  waitingForModel: (props, askCancel) => <><p>Waiting: this export uses the {props.modelName} model. It continues when {props.modelName} is in use again (Settings → Voice model).</p><div className={desktop.actions}><CancelButton onAsk={askCancel} /></div></>,
  running: (props, askCancel) => (
    <>
      <ExportProgress label="Exporting" timeLeftText={props.timeLeftText} sentencesDone={props.sentencesDone} sentencesTotal={props.sentencesTotal} />
      {props.awakeText !== null && <p className={desktop.meta}>{props.awakeText}</p>}
      <div className={desktop.actions}><PauseButton onPause={props.onPause} /><CancelButton onAsk={askCancel} /></div>
    </>
  ),
  paused: (props, askCancel) => (
    <>
      <ExportProgress label="Paused" timeLeftText={null} sentencesDone={props.sentencesDone} sentencesTotal={props.sentencesTotal} />
      {props.pauseReason !== null && <p>{props.pauseReason} The finished parts are kept.</p>}
      <div className={desktop.actions}><button type="button" className={`${controls.button} ${controls.primary}`} disabled={!props.canStart} onClick={props.onContinue}>Continue</button><CancelButton onAsk={askCancel} /></div>
    </>
  ),
  waitingForVoice: (props, askCancel) => (
    <>
      <ExportProgress label="Paused" timeLeftText={null} sentencesDone={props.sentencesDone} sentencesTotal={props.sentencesTotal} />
      <p className={desktop.meta}>It goes on by itself when there is a voice again.</p>
      <div className={desktop.actions}><CancelButton onAsk={askCancel} /></div>
    </>
  ),
  noSpace: (props) => (
    <>
      <NoticeBox kind="error"><p>{noSpaceText(props.missingSpace)}</p></NoticeBox>
      <div className={desktop.actions}><button type="button" className={`${controls.button} ${controls.primary}`} onClick={props.onStart}>Try again</button></div>
    </>
  ),
  storageFull: (props, askCancel) => (
    <>
      <NoticeBox kind="error"><p>The export stopped: the disk is full. The finished parts are kept. Free up space, then continue.</p></NoticeBox>
      <div className={desktop.actions}><button type="button" className={`${controls.button} ${controls.primary}`} onClick={props.onContinue}>Continue</button><CancelButton onAsk={askCancel} /></div>
    </>
  ),
  failed: (props) => (
    <>
      <NoticeBox kind="error"><p>The export stopped and can't continue. Start it again.</p></NoticeBox>
      <div className={desktop.actions}><button type="button" className={`${controls.button} ${controls.primary}`} onClick={props.onStart}>Start again</button></div>
    </>
  ),
  done: (props) => (
    <>
      <Ok>Audiobook ready</Ok>
      <p>{[props.durationText, props.fileBytes !== null && formatMb(props.fileBytes), 'M4B', props.fileVoiceName].filter(Boolean).join(' · ')}</p>
      {props.unreadText !== null && <p>{props.unreadText}</p>}
      <div className={desktop.actions}>
        <button type="button" className={`${controls.button} ${controls.primary}`} onClick={props.onSaveAs}>Save as…</button>
        <button type="button" className={controls.button} onClick={props.onReveal}>Show in folder</button>
        <ExportAgainButton onStart={props.onStart} />
      </div>
      <p className={styles.help}>{SAVE_AS_HELP}</p>
    </>
  ),
  moving: () => <><p>Moving…</p><ProgressBar percent={null} label="Moving the file" /></>,
  saved: (props) => (
    <>
      <Ok>Saved to {props.savedPath === null ? '' : folderNameOf(props.savedPath)}</Ok>
      {props.savedPath !== null && <PathText path={props.savedPath} />}
      {props.unreadText !== null && <p>{props.unreadText}</p>}
      <div className={desktop.actions}>
        <button type="button" className={`${controls.button} ${controls.primary}`} onClick={props.onReveal}>Show in folder</button>
        <ExportAgainButton onStart={props.onStart} />
      </div>
    </>
  ),
  saveFailed: (props) => (
    <>
      <NoticeBox kind="error"><p>{props.saveFailedStorageFull ? "There isn't enough space on that drive. The file is still in Lectrice." : "Couldn't save there. The file is still in Lectrice."}</p></NoticeBox>
      <div className={desktop.actions}><button type="button" className={`${controls.button} ${controls.primary}`} onClick={props.onSaveAs}>Save as…</button></div>
    </>
  ),
  fileGone: (props) => (
    <>
      <NoticeBox kind="error"><p>The file isn't there any more. It may have been moved or deleted.</p></NoticeBox>
      <div className={desktop.actions}><ExportAgainButton onStart={props.onStart} /></div>
    </>
  ),
};

/** UX3: the pill popover's export section on desktop (M4B only; Save as… moves the file; ffmpeg help on Linux). */
export const DesktopExportPanel = (props: DesktopExportPanelProps) => {
  const [isConfirmingCancel, setIsConfirmingCancel] = useState(false);
  const confirmCancel = () => {
    setIsConfirmingCancel(false);
    props.onCancel();
  };
  return (
    <>
      {PHASE_VIEW[props.phase](props, () => setIsConfirmingCancel(true))}
      {props.errorMessage !== null && <p className={desktop.errorText} role="alert">{props.errorMessage}</p>}
      {isConfirmingCancel && <ConfirmDialog title="Cancel this export?" text="The parts made so far are deleted." cancelLabel="Keep exporting" confirmLabel="Cancel export" danger onCancel={() => setIsConfirmingCancel(false)} onConfirm={confirmCancel} />}
    </>
  );
};
