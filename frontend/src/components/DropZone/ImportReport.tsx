import { MAX_FILES_AT_ONCE } from '../../config/constants';
import type { ImportState } from '../../hooks/importQueue';
import { failedText, leftOutText } from '../../utils/importQueueText';
import styles from './ImportReport.module.css';
import { importErrorCopy } from './importErrorCopy';

/** After several PDFs: which ones could not be opened and why, together in one place. */
export const ImportReport = ({ total, failures, leftOut }: Omit<Extract<ImportState, { phase: 'ended' }>, 'phase'>) => (
  <div className={styles.report} role="alert">
    {failures.length > 0 && (
      <>
        <h2 className={styles.title}>{failedText(failures.length, total)}</h2>
        <ul className={styles.list}>
          {failures.map(({ fileName, error }, at) => <li key={at}><b>{fileName}</b> {importErrorCopy(error).body}</li>)}
        </ul>
      </>
    )}
    {leftOut > 0 && <p className={styles.text}>{leftOutText(leftOut, MAX_FILES_AT_ONCE)}</p>}
  </div>
);
