import type { DocumentSummary } from '../../types/document';
import { MAX_BOOK_NAME_LENGTH, pdfOwnName } from '../../utils/bookName';
import { documentTitle } from '../../utils/documentTitle';
import { NameDialog } from '../NameDialog/NameDialog';
import styles from './RenameBookDialog.module.css';

interface RenameBookDialogProps {
  book: DocumentSummary;
  isSaving: boolean;
  problem: string | null;
  onSave: (typed: string) => void;
  onReset: () => void;
  onClose: () => void;
}

/** F15-A: the book's new name, or back to the one its PDF has. */
export const RenameBookDialog = ({ book, isSaving, problem, onSave, onReset, onClose }: RenameBookDialogProps) => (
  <NameDialog title="Rename this book" action="Rename" initialName={documentTitle(book)} maxLength={MAX_BOOK_NAME_LENGTH} isSaving={isSaving} problem={problem} onSave={onSave} onClose={onClose}>
    {book.title !== book.pdfTitle && <button type="button" className={styles.own} disabled={isSaving} onClick={onReset}>Use the PDF's own name: {pdfOwnName(book)}</button>}
  </NameDialog>
);
