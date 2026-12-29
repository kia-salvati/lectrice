import { useCallback, useEffect, useMemo, useRef } from 'react';
import { useAnnounced } from '../../components/Announcer/useAnnounce';
import { BookFinder } from '../../components/BookFinder/BookFinder';
import { BookList } from '../../components/BookList/BookList';
import type { BookSound } from '../../components/BookRow/BookRow';
import { FirstBookCard } from '../../components/FirstBookCard/FirstBookCard';
import { ImportLine } from '../../components/ImportLine/ImportLine';
import { ImportReport } from '../../components/ImportReport/ImportReport';
import { LeftNotesBox } from '../../components/LeftNotesBox/LeftNotesBox';
import { LibraryHeader } from '../../components/LibraryHeader/LibraryHeader';
import { NoticeBox } from '../../components/NoticeBox/NoticeBox';
import { PlayerRoom } from '../../components/PlayerRoom/PlayerRoom';
import { RenameBookDialog } from '../../components/RenameBookDialog/RenameBookDialog';
import { StatusBanner } from '../../components/StatusBanner/StatusBanner';
import { MAX_UPLOAD_MB } from '../../config/constants';
import { retryLeftNote, useLeftNotes } from '../../hooks/leftNotes';
import { readAloudSetting, speedSetting, usePauses } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import { createUncountedBooks } from '../../hooks/uncountedBooks';
import type { UncountedBooks } from '../../hooks/uncountedBooks';
import type { BookPages } from '../../hooks/useBookPages';
import { useBookRename } from '../../hooks/useBookRename';
import type { Imports } from '../../hooks/useImportQueue';
import { useLeftBook } from '../../hooks/useLeftBook';
import { useLibrary } from '../../hooks/useLibrary';
import { usePdfChooser } from '../../hooks/usePdfChooser';
import { useShortcuts } from '../../hooks/useShortcuts';
import { dropComing, forgetFailedStart, togglePlay, usePlayer } from '../../player/playerStore';
import { startBook } from '../../player/startBook';
import controls from '../../styles/controls.module.css';
import type { DocumentId, DocumentSummary } from '../../types/document';
import { booksFoundText } from '../../utils/bookProgress';
import { damagedBooksText } from '../../utils/damagedBookText';
import { speedRate } from '../../utils/speed';
import { waitingBooksText } from '../../utils/waitingBooksText';
import { LibraryBookRow } from './LibraryBookRow';
import type { BookActions } from './LibraryBookRow';
import styles from './LibraryPage.module.css';

interface LibraryPageProps {
  /** The PDFs being added. The app owns them, so they go on while a book is open. */
  imports: Imports;
  /** Right end of the header (the desktop's Settings button). */
  headerActions?: React.ReactNode;
  /** A strip under the header (the desktop's voice download). */
  notice?: React.ReactNode;
  /** ▶ was pressed at this book, and nothing can speak: whoever knows how to get a voice shows it. Null: there is one, or Play brings it. */
  onVoiceMissing: ((documentId: DocumentId) => void) | null;
  /** Opens the audiobook of a book (desktop); without it a book's menu doesn't offer it. */
  onMakeAudiobook?: (book: DocumentSummary) => void;
  /** Asks about removing a book (desktop); without it a book's menu doesn't offer it. */
  onRemoveBook?: (book: DocumentSummary) => void;
  /** A book has another name now, as the server keeps it. */
  onBookRenamed?: (book: DocumentSummary) => void;
  /** Another number reads the recent documents again. */
  listVersion?: number;
  /** Books of a restored backup (desktop) whose PDF isn't here yet. */
  waitingBooks?: number;
}

const Books = ({ pages, heading, actions }: { pages: BookPages; heading: string; actions: BookActions }) => {
  const [readAloud] = useStoredSetting(readAloudSetting);
  const [speedPercent] = useStoredSetting(speedSetting);
  const pauses = usePauses();
  return (
    <BookList heading={heading} hasMore={pages.books.length < pages.total} isLoadingMore={pages.isLoadingMore} moreErrorText={pages.moreError?.message ?? null} onShowMore={pages.loadMore}>
      {pages.books.map((book) => <LibraryBookRow key={book.id} book={book} now={pages.loadedAt} readAloud={readAloud} pauses={pauses} rate={speedRate(speedPercent)} actions={actions} />)}
    </BookList>
  );
};

const FoundBooks = ({ found, actions }: { found: BookPages; actions: BookActions }) => {
  const heading = booksFoundText(found.total);
  useAnnounced(found.status === 'failed' ? '' : heading);
  if (found.status === 'failed') return <StatusBanner message={found.error?.message ?? 'The books could not be searched.'} actions={<button type="button" className={controls.button} onClick={found.reload}>Try again</button>} />;
  if (found.total === 0) return <p className={styles.message}>No book has these words in its name.</p>;
  return <Books pages={found} heading={heading} actions={actions} />;
};

export const LibraryPage = ({ imports, headerActions, notice, onVoiceMissing, onMakeAudiobook, onRemoveBook, onBookRenamed, listVersion = 0, waitingBooks = 0 }: LibraryPageProps) => {
  const { all, finder, damaged, reload, replaceBook } = useLibrary(listVersion + imports.libraryVersion);
  const leftNotes = useLeftNotes();
  const rename = useBookRename((book) => {
    replaceBook(book);
    onBookRenamed?.(book);
  });
  useLeftBook(usePlayer(({ heard }) => heard?.document.id ?? null), replaceBook);

  const uncountedRef = useRef<UncountedBooks | null>(null);
  useEffect(() => {
    const uncounted = createUncountedBooks(replaceBook);
    uncountedRef.current = uncounted;
    return () => uncounted.close();
  }, [replaceBook]);
  useEffect(() => forgetFailedStart, []);

  const play = (book: DocumentSummary, sound: BookSound, isFinished: boolean) => {
    if (sound === 'opening') dropComing();
    else if (sound === 'playing' || sound === 'preparing') togglePlay();
    else if (onVoiceMissing) onVoiceMissing(book.id);
    else startBook({ documentId: book.id, isFinished });
  };
  /** The page's functions of now, for rows that don't see them change. */
  const latestRef = useRef({ play, rename: rename.ask, onMakeAudiobook, onRemoveBook });
  useEffect(() => {
    latestRef.current = { play, rename: rename.ask, onMakeAudiobook, onRemoveBook };
  });
  const makesAudiobooks = onMakeAudiobook !== undefined;
  const removesBooks = onRemoveBook !== undefined;
  const actions = useMemo<BookActions>(() => ({
    onPlay: (...args) => latestRef.current.play(...args),
    onRename: (book) => latestRef.current.rename(book),
    onMakeAudiobook: makesAudiobooks ? (book) => latestRef.current.onMakeAudiobook?.(book) : undefined,
    onRemove: removesBooks ? (book) => latestRef.current.onRemoveBook?.(book) : undefined,
    onUncountedSeen: (documentId) => uncountedRef.current?.want(documentId),
  }), [makesAudiobooks, removesBooks]);

  const chooser = usePdfChooser(imports.addFiles);
  const openButtonRef = useRef<HTMLButtonElement>(null);
  const cardButtonRef = useRef<HTMLButtonElement>(null);
  const focusOpenPdf = useCallback(() => (cardButtonRef.current ?? openButtonRef.current)?.focus({ preventScroll: true }), []);

  const finderRef = useRef<HTMLInputElement>(null);
  useShortcuts({
    find: () => {
      if (finderRef.current === null) return false;
      finderRef.current.focus();
      finderRef.current.select();
    },
  });

  const { state } = imports;
  const isReading = state.phase === 'importing' || state.phase === 'opening';
  const isEmpty = all.status === 'ready' && all.books.length === 0;
  const hasCard = isEmpty && !isReading;

  const books = () => {
    if (all.status === 'loading') return <p className={styles.message} role="status">Loading recent documents…</p>;
    if (all.status === 'failed') return <StatusBanner message={all.error?.message ?? 'Recent documents could not be loaded.'} actions={<button type="button" className={controls.button} onClick={reload}>Try again</button>} />;
    if (isEmpty) return waitingBooks > 0 && <p className={styles.message}>{waitingBooksText(waitingBooks)}</p>;
    return finder.found ? <FoundBooks found={finder.found} actions={actions} /> : <Books pages={all} heading="Recent documents" actions={actions} />;
  };

  return (
    <PlayerRoom className={styles.page}>
      <LibraryHeader actions={<><button ref={openButtonRef} type="button" className={hasCard ? controls.button : `${controls.button} ${controls.primary}`} onClick={chooser.open}>Open PDF…</button>{headerActions}</>} />
      {notice}
      <div className={styles.content}>
        {state.phase === 'ended' && <ImportReport report={state} onChoose={chooser.open} onDismiss={() => {
          imports.dismissReport();
          focusOpenPdf();
        }} />}
        {hasCard && <FirstBookCard maxUploadMb={MAX_UPLOAD_MB} buttonRef={cardButtonRef} onOpenPdf={chooser.open} />}
        <LeftNotesBox notes={leftNotes} books={all.books} onRetry={retryLeftNote} />
        {damaged.length > 0 && <NoticeBox kind="warning"><p>{damagedBooksText(damaged)}</p></NoticeBox>}
        {all.books.length > 0 && <BookFinder query={finder.query} onQueryChange={finder.setQuery} fieldRef={finderRef} />}
        <div>
          <ImportLine state={state} onSkip={imports.skip} onCancelAll={imports.cancelAll} onFocusLost={focusOpenPdf} />
          {books()}
        </div>
      </div>
      {chooser.input}
      {rename.book && <RenameBookDialog key={rename.book.id} book={rename.book} isSaving={rename.isSaving} problem={rename.problem} onSave={rename.save} onReset={rename.reset} onClose={rename.close} />}
    </PlayerRoom>
  );
};
