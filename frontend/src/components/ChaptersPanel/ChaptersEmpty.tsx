import styles from './ChaptersPanel.module.css';

/** A book whose PDF had neither an outline nor headings the cleaner could use. */
export const ChaptersEmpty = () => <p className={styles.empty}>No chapters: this PDF has no table of contents or headings Lectrice could detect. The field above finds words in the text.</p>;
