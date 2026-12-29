import { useCallback, useEffect, useRef } from 'react';
import { MAX_FILES_AT_ONCE } from '../../config/constants';
import type { ImportState } from '../../hooks/importQueue';
import { useEscapeKey } from '../../hooks/useEscapeKey';
import controls from '../../styles/controls.module.css';
import { progressText, tooManyText } from '../../utils/importQueueText';
import { useAnnounced } from '../Announcer/useAnnounce';
import { AddPdfIcon } from '../icons/icons';
import styles from './ImportLine.module.css';

interface ImportLineProps {
  state: ImportState;
  onSkip: () => void;
  onCancelAll: () => void;
  /** The line went with its buttons, and one of them had the focus or was meant with Escape: the keyboard goes on from where the import was started. */
  onFocusLost: () => void;
}

const Reading = ({ fileName, countText, progress, note, children }: { fileName: string; countText: string | null; progress: React.ReactNode; note: string | null; children: React.ReactNode }) => {
  useAnnounced(countText === null ? `Reading ${fileName}…` : `Reading ${fileName}… ${countText}`);
  return (
    <div className={styles.line}>
      <span className={styles.icon}><AddPdfIcon /></span>
      <div className={styles.main}>
        <p className={styles.name}>Reading <bdi>{fileName}</bdi>…{countText !== null && <span className={styles.muted}> · {countText}</span>}</p>
        {progress}
        {note !== null && <p className={styles.muted}>{note}</p>}
      </div>
      <div className={styles.actions}>{children}</div>
    </div>
  );
};

/** One PDF and no other. Escape cancels it. */
const ReadingOne = ({ fileName, onCancel }: { fileName: string; onCancel: () => void }) => {
  useEscapeKey(onCancel);
  return (
    <Reading fileName={fileName} countText={null} note={null} progress={<progress className={styles.progress} aria-label="Preparing document" />}>
      <button type="button" className={controls.button} onClick={onCancel}>Cancel</button>
    </Reading>
  );
};

/** While PDFs are read: one line above the books. No Escape for several: one stray key would throw away the whole queue. */
export const ImportLine = ({ state, onSkip, onCancelAll, onFocusLost }: ImportLineProps) => {
  const losesFocusRef = useRef(false);
  const { phase } = state;
  useEffect(() => {
    if (phase === 'importing' || !losesFocusRef.current) return;
    losesFocusRef.current = false;
    onFocusLost();
  }, [phase, onFocusLost]);

  const cancelAll = useCallback(() => {
    losesFocusRef.current = true;
    onCancelAll();
  }, [onCancelAll]);

  if (state.phase === 'opening') return <ReadingOne fileName={state.fileName} onCancel={onCancelAll} />;
  if (state.phase !== 'importing') return null;
  const { fileName, number, total, leftOut } = state;
  const countText = progressText(number, total);
  return (
    <div onFocus={() => { losesFocusRef.current = true; }} onBlur={() => { losesFocusRef.current = false; }}>
      {total === 1 ? <ReadingOne fileName={fileName} onCancel={cancelAll} /> : (
        // Half of the running file counts, so the bar is never empty while the first one is read.
        <Reading fileName={fileName} countText={countText} note={leftOut > 0 ? tooManyText(MAX_FILES_AT_ONCE) : null} progress={<progress className={styles.progress} aria-label="Adding PDFs" aria-valuetext={countText} value={number - .5} max={total} />}>
          <button type="button" className={controls.button} onClick={onSkip}>Skip this one</button>
          <button type="button" className={controls.button} onClick={cancelAll}>Cancel all</button>
        </Reading>
      )}
    </div>
  );
};
