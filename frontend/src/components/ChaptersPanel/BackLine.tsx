import { UndoIcon } from '../icons/icons';
import styles from './ChaptersPanel.module.css';

/** The first line of the chapter list while there is a way back after a jump. */
export const BackLine = ({ pageText, onBack }: { pageText: string; onBack: () => void }) => (
  <div data-panel-line><button type="button" className={styles.backLine} data-panel-row onClick={onBack}><UndoIcon /><span>Back to where you were</span><span className={styles.backPage}>{pageText}</span></button></div>
);
