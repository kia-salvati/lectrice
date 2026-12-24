import { useState } from 'react';
import { DropZone } from '../../components/DropZone/DropZone';
import { LeftNotesBox } from '../../components/LeftNotesBox/LeftNotesBox';
import { LibraryHeader } from '../../components/LibraryHeader/LibraryHeader';
import { NoticeBox } from '../../components/NoticeBox/NoticeBox';
import { RecentDocumentList } from '../../components/RecentDocumentList/RecentDocumentList';
import { RenameBookDialog } from '../../components/RenameBookDialog/RenameBookDialog';
import { StatusBanner } from '../../components/StatusBanner/StatusBanner';
import { MAX_UPLOAD_MB } from '../../config/constants';
import { routeHref } from '../../config/routes';
import { retryLeftNote, useLeftNotes } from '../../hooks/leftNotes';
import { useBookRename } from '../../hooks/useBookRename';
import type { Imports } from '../../hooks/useImportQueue';
import { useLibrary } from '../../hooks/useLibrary';
import type { Library } from '../../hooks/useLibrary';
import controls from '../../styles/controls.module.css';
import type { DocumentId, DocumentSummary } from '../../types/document';
import { damagedBooksText } from '../../utils/damagedBookText';
import { waitingBooksText } from '../../utils/waitingBooksText';
import styles from './LibraryPage.module.css';

interface LibraryPageProps {
  /** The PDFs being added. The app owns them, so they go on while a book is open. */
  imports: Imports;
  /** Right end of the header (the desktop's Settings button). */
  headerActions?: React.ReactNode;
  /** A strip under the header (the desktop's voice download). */
  notice?: React.ReactNode;
  /** Asks about removing a book (desktop); without it a book's menu doesn't offer it. */
  onRemoveBook?: (book: DocumentSummary) => void;
  /** A book has another name now, as the server keeps it. */
  onBookRenamed?: (book: DocumentSummary) => void;
  /** Another number reads the recent documents again. */
  listVersion?: number;
  /** Books of a restored backup (desktop) whose PDF isn't here yet. */
  waitingBooks?: number;
}

const hrefFor = (documentId: DocumentId): string => routeHref({ name: 'reader', documentId });

const RecentSection = ({ library, waitingBooks, onRenameBook, onRemoveBook }: { library: Library; waitingBooks: number; onRenameBook: (book: DocumentSummary) => void } & Pick<LibraryPageProps, 'onRemoveBook'>) => {
  if (library.recentStatus === 'loading') return <p className={styles.message} role="status">Loading recent documents…</p>;
  if (library.recentStatus === 'failed') {
    return <StatusBanner message={library.recentError?.message ?? 'Recent documents could not be loaded.'} actions={<button type="button" className={controls.button} onClick={library.reloadRecent}>Try again</button>} />;
  }
  if (library.recent.length === 0) {
    return (
      <>
        {library.damaged.length === 0 && <p className={styles.message}>No documents yet. Open a PDF to start.</p>}
        {waitingBooks > 0 && <p className={styles.message}>{waitingBooksText(waitingBooks)}</p>}
      </>
    );
  }
  return <RecentDocumentList documents={library.recent} now={library.recentLoadedAt} hrefFor={hrefFor} hasMore={library.recent.length < library.total} isLoadingMore={library.isLoadingMore} moreErrorText={library.moreError?.message ?? null} onShowMore={library.loadMore} onRename={onRenameBook} onRemove={onRemoveBook} />;
};

export const LibraryPage = ({ imports, headerActions, notice, onRemoveBook, onBookRenamed, listVersion = 0, waitingBooks = 0 }: LibraryPageProps) => {
  const library = useLibrary(listVersion + imports.libraryVersion);
  const { replaceBook } = library;
  const leftNotes = useLeftNotes();
  const rename = useBookRename((book) => {
    replaceBook(book);
    onBookRenamed?.(book);
  });
  // A counter, because dragleave fires every time the pointer crosses a child element.
  const [dragDepth, setDragDepth] = useState(0);

  const handleDragEnter = (event: React.DragEvent) => {
    event.preventDefault();
    setDragDepth((depth) => depth + 1);
  };
  const handleDragOver = (event: React.DragEvent) => event.preventDefault();
  const handleDragLeave = () => setDragDepth((depth) => Math.max(0, depth - 1));
  const handleDrop = (event: React.DragEvent) => {
    event.preventDefault();
    setDragDepth(0);
    imports.addFiles(Array.from(event.dataTransfer.files));
  };

  return (
    <div className={styles.page} onDragEnter={handleDragEnter} onDragOver={handleDragOver} onDragLeave={handleDragLeave} onDrop={handleDrop}>
      <LibraryHeader actions={headerActions} />
      {notice}
      <DropZone importState={imports.state} isDragging={dragDepth > 0} maxUploadMb={MAX_UPLOAD_MB} onFilesChosen={imports.addFiles} onSkip={imports.skip} onCancelAll={imports.cancelAll} />
      <div className={styles.recent}>
        <LeftNotesBox notes={leftNotes} books={library.recent} onRetry={retryLeftNote} />
        {library.damaged.length > 0 && <NoticeBox kind="warning"><p>{damagedBooksText(library.damaged)}</p></NoticeBox>}
        <RecentSection library={library} waitingBooks={waitingBooks} onRenameBook={rename.ask} onRemoveBook={onRemoveBook} />
      </div>
      {rename.book && <RenameBookDialog key={rename.book.id} book={rename.book} isSaving={rename.isSaving} problem={rename.problem} onSave={rename.save} onReset={rename.reset} onClose={rename.close} />}
    </div>
  );
};
