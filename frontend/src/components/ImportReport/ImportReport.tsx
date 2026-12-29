import { MAX_FILES_AT_ONCE } from '../../config/constants';
import type { ImportState } from '../../hooks/importQueue';
import controls from '../../styles/controls.module.css';
import { failedText, leftOutText } from '../../utils/importQueueText';
import { CloseIcon } from '../icons/icons';
import styles from './ImportReport.module.css';
import { importErrorCopy } from './importErrorCopy';

interface ImportReportProps {
  report: Extract<ImportState, { phase: 'ended' }>;
  onChoose: () => void;
  onDismiss: () => void;
}

/** After PDFs that could not be opened: which ones and why, together in one place. */
export const ImportReport = ({ report: { total, failures, leftOut }, onChoose, onDismiss }: ImportReportProps) => {
  const onlyFailure = total === 1 && leftOut === 0 ? failures[0] : undefined;
  const title = onlyFailure ? importErrorCopy(onlyFailure.error).title : failures.length > 0 ? failedText(failures.length, total) : null;
  return (
    <div className={styles.report} role="alert">
      <div className={styles.text}>
        {title !== null && <h2 className={styles.title}>{title}</h2>}
        {failures.length > 0 && (
          <ul className={styles.list}>
            {failures.map(({ fileName, error }, at) => <li key={at}><b>{fileName}</b> {importErrorCopy(error).body}</li>)}
          </ul>
        )}
        {leftOut > 0 && <p className={styles.leftOut}>{leftOutText(leftOut, MAX_FILES_AT_ONCE)}</p>}
        {onlyFailure && <div><button type="button" className={controls.button} onClick={onChoose}>Choose another PDF</button></div>}
      </div>
      <button type="button" className={`${controls.iconButton} ${styles.dismiss}`} aria-label="Dismiss" onClick={onDismiss}><CloseIcon /></button>
    </div>
  );
};
