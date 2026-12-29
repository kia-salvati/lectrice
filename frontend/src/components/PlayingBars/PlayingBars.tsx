import styles from './PlayingBars.module.css';

/** Beside the name of the book that is heard, while it plays. */
export const PlayingBars = () => <span className={styles.bars} aria-hidden="true"><i /><i /><i /></span>;
