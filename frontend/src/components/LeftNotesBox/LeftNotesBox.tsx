import type { LeftNote } from '../../hooks/leftNotes';
import controls from '../../styles/controls.module.css';
import type { DocumentSummary } from '../../types/document';
import { NoticeBox } from '../NoticeBox/NoticeBox';
import styles from './LeftNotesBox.module.css';

interface LeftNotesBoxProps {
  notes: readonly LeftNote[];
  /** Where a book's name is known from. */
  books: readonly DocumentSummary[];
  onRetry: (note: LeftNote) => void;
}

/** In the library: notes that could not be saved when their book was left. The window asks once before it closes over them. */
export const LeftNotesBox = ({ notes, books, onRetry }: LeftNotesBoxProps) => notes.map((note) => {
  const title = books.find((book) => book.id === note.documentId)?.title;
  return (
    <NoticeBox key={`${note.documentId}/${note.sentenceId}`} kind="error">
      <div className={styles.line}>
        <p>{title && `In “${title}”: `}{note.problem}</p>
        <button type="button" className={controls.button} onClick={() => onRetry(note)}>Save the note</button>
      </div>
    </NoticeBox>
  );
});
