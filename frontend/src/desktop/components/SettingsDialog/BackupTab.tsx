import { useEffect, useRef, useState } from 'react';
import { ModalDialog } from '../../../components/ModalDialog/ModalDialog';
import { NoticeBox } from '../../../components/NoticeBox/NoticeBox';
import controls from '../../../styles/controls.module.css';
import type { BackupSummary, RestoreReport } from '../../commands/types';
import type { Backup } from '../../hooks/useBackup';
import desktop from '../../styles/controls.module.css';
import { forgetWaitingText, formatDay, madeText, reportLines, reportTitle, savedText, summaryLines, waitingLine } from '../../utils/backupText';
import { ConfirmDialog } from '../ConfirmDialog/ConfirmDialog';
import styles from './BackupTab.module.css';

const Lines = ({ lines }: { lines: readonly string[] }) => <ul className={styles.lines}>{lines.map((line) => <li key={line}>{line}</li>)}</ul>;

/** Comes into view by itself: with large letters it can be further down than the window shows. */
const Problem = ({ text }: { text: string }) => {
  const boxRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    boxRef.current?.scrollIntoView({ block: 'nearest' });
  }, []);
  return <div ref={boxRef}><NoticeBox kind="error"><p>{text}</p></NoticeBox></div>;
};

interface RestoreQuestionProps {
  summary: BackupSummary;
  isRestoring: boolean;
  problem: string | null;
  onRestore: (withSettings: boolean) => void;
  onClose: () => void;
}

/** While it restores, the buttons are only marked as off: a disabled one would lose the keyboard's focus. */
const RestoreQuestion = ({ summary, isRestoring, problem, onRestore, onClose }: RestoreQuestionProps) => {
  const [withSettings, setWithSettings] = useState(true);
  return (
    <ModalDialog
      title="Restore this backup?"
      showClose={false}
      isMessage
      canClose={!isRestoring}
      onClose={onClose}
      footer={(
        <>
          <button type="button" className={controls.button} aria-disabled={isRestoring} onClick={onClose}>Cancel</button>
          <button type="button" className={`${controls.button} ${controls.primary}`} aria-disabled={isRestoring} onClick={() => onRestore(withSettings && summary.hasSettings)}>{isRestoring ? 'Restoring…' : 'Restore'}</button>
        </>
      )}
    >
      <div className={styles.stack}>
        <p>{madeText(summary)}</p>
        <Lines lines={summaryLines(summary)} />
        <p>When a book has a place here and in the backup, the newer one is kept. Of two different notes at one bookmark, the one changed later is kept. Everything else that is here stays.</p>
        {summary.hasSettings && (
          <label className={styles.choice}>
            <input type="checkbox" checked={withSettings} disabled={isRestoring} onChange={(event) => setWithSettings(event.target.checked)} />
            <span>Use the settings from the backup too</span>
          </label>
        )}
        {problem !== null && <Problem text={problem} />}
      </div>
    </ModalDialog>
  );
};

const RestoredReport = ({ report, openBooks, onClose }: { report: RestoreReport; openBooks: number; onClose: () => void }) => {
  const lines = reportLines(report, openBooks);
  return (
    <ModalDialog title={reportTitle(report)} showClose={false} isMessage onClose={onClose} footer={<button type="button" className={`${controls.button} ${controls.primary}`} onClick={onClose}>Done</button>}>
      <div className={styles.stack}>{lines.length > 0 ? <Lines lines={lines} /> : <p>There was nothing new in it.</p>}</div>
    </ModalDialog>
  );
};

const WaitingBooks = ({ count, isBusy, onForget }: { count: number; isBusy: boolean; onForget: () => void }) => {
  const [isAsking, setIsAsking] = useState(false);
  const forget = () => {
    setIsAsking(false);
    onForget();
  };
  return (
    <div className={desktop.actions}>
      <span className={desktop.meta}>{waitingLine(count)}</span>
      <button type="button" className={desktop.textButton} aria-disabled={isBusy} onClick={() => !isBusy && setIsAsking(true)}>Forget</button>
      {isAsking && <ConfirmDialog {...forgetWaitingText(count)} cancelLabel="Cancel" confirmLabel="Forget" danger onCancel={() => setIsAsking(false)} onConfirm={forget} />}
    </div>
  );
};

/** F11-A: places, bookmarks, notes, names and settings in one file, and back. */
export const BackupTab = ({ backup, waitingBooks }: { backup: Backup; waitingBooks: number }) => {
  const { step, problem, savedAt, show } = backup;
  useEffect(show, [show]);
  const isBusy = step.kind === 'busy';
  const status = step.kind === 'saved' ? savedText(step.backup) : `Last saved: ${savedAt === null ? 'never' : formatDay(savedAt)}`;
  return (
    <div className={styles.stack}>
      <p>A backup is one small file with your places, bookmarks with their notes, book names and settings. It does not hold the PDFs.</p>
      <div className={desktop.actions}>
        <button type="button" className={`${controls.button} ${controls.primary} ${styles.action}`} aria-disabled={isBusy} onClick={backup.save}>Save a backup…</button>
        <button type="button" className={`${controls.button} ${styles.action}`} aria-disabled={isBusy} onClick={backup.open}>Restore…</button>
      </div>
      <p className={desktop.meta}>The file shows which books you read, and your notes. Keep it where only you can open it.</p>
      <p className={desktop.meta} role="status">{status}</p>
      {waitingBooks > 0 && <WaitingBooks count={waitingBooks} isBusy={isBusy} onForget={backup.forgetWaiting} />}
      {problem !== null && step.kind === 'idle' && <Problem text={problem} />}
      {(step.kind === 'asking' || step.kind === 'restoring') && <RestoreQuestion key={step.token} summary={step.summary} isRestoring={step.kind === 'restoring'} problem={problem} onRestore={backup.restore} onClose={backup.close} />}
      {step.kind === 'restored' && <RestoredReport report={step.report} openBooks={step.openBooks} onClose={backup.close} />}
    </div>
  );
};
