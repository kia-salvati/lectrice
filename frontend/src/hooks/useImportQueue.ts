import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useAnnounce } from '../components/Announcer/useAnnounce';
import { MAX_FILES_AT_ONCE } from '../config/constants';
import type { DocumentId } from '../types/document';
import { addedNewsText, addedPdfs } from '../utils/importQueueText';
import type { AddedPdfs } from '../utils/importQueueText';
import { useIsWritingNote } from './leftNotes';
import { useIsAsked } from './openDialogs';
import { IDLE, createImportQueue } from './importQueue';
import type { AddOptions, ImportQueue, ImportState } from './importQueue';
import { pdfFileSource } from './pdfFileSource';

export type ImportCardState = Extract<ImportState, { phase: 'importing' | 'ended' }>;

interface UseImportQueueArgs {
  /** The library is on screen: it shows the queue itself, and a single book opens when it is ready, unless somebody is asked something. */
  isLibraryShown: boolean;
  /** The settings cover the page. Nothing changes behind them. */
  isInSettings?: boolean;
  /** A book is read: another one would only be in the way, so it is told and not opened. */
  isBeingRead: boolean;
  onOpenBook: (documentId: DocumentId) => void;
  /** A PDF from the file manager: its book is wanted on the screen, whatever is there. */
  onShowBook?: (documentId: DocumentId) => void;
  /** The book on the screen: once it is there, nobody needs a way to it. */
  bookOnScreen?: DocumentId | null;
  onBookAdded?: (documentId: DocumentId) => void;
}

/** "garden.pdf was added · Open". Another `id` is another message. */
export interface AddedNews extends AddedPdfs { id: number; }

export interface Imports extends Pick<ImportQueue, 'add' | 'skip' | 'cancelAll'> {
  state: ImportState;
  /** What another page than the library should tell about the queue; null when there is nothing, or it was dismissed. */
  card: ImportCardState | null;
  dismissCard: () => void;
  /** Books that came in and were not opened, until it is dismissed; screen readers have been told. */
  added: AddedNews | null;
  dismissAdded: (id: number) => void;
  addFiles: (files: readonly File[], options?: AddOptions) => void;
  /** Takes the report about what failed away. */
  dismissReport: () => void;
  /** Another number means the list of books may have changed. */
  libraryVersion: number;
}

/** The PDFs being added. It lives above the pages, so the queue goes on while a book is open. */
export const useImportQueue = ({ isLibraryShown, isInSettings = false, isBeingRead, onOpenBook, onShowBook = onOpenBook, bookOnScreen = null, onBookAdded }: UseImportQueueArgs): Imports => {
  const announce = useAnnounce();
  const [state, setState] = useState<ImportState>(IDLE);
  const [libraryVersion, setLibraryVersion] = useState(0);
  const [isCardDismissed, setIsCardDismissed] = useState(false);
  const [added, setAdded] = useState<AddedNews | null>(null);
  /** It is shown as soon as the question that is open has its answer. */
  const toBeShownRef = useRef<DocumentId | null>(null);
  const isAsked = useIsAsked();
  const isWritingNote = useIsWritingNote();
  const [queue] = useState(() => createImportQueue(MAX_FILES_AT_ONCE));

  // After every render, so the queue always calls the functions of the page that is shown now.
  useEffect(() => queue.listen({
    onState: (next) => {
      // Only the library has a page that gives way to the book, and forgets this with it.
      setState(next.phase === 'opening' && !isLibraryShown ? IDLE : next);
      // A dismissed card comes back for a new run and for what its end has to tell.
      if (next.phase !== 'importing' || next.number === 1) setIsCardDismissed(false);
    },
    onLibraryChanged: (added) => {
      setLibraryVersion((version) => version + 1);
      if (added !== null) onBookAdded?.(added);
    },
    openBook: (documentId, opens) => {
      if (isWritingNote || (isBeingRead && opens !== 'atOnce')) return false;
      if (opens === 'atOnce') {
        if (isAsked) toBeShownRef.current = documentId;
        else onShowBook(documentId);
        return true;
      }
      if (isAsked || isInSettings || (!isLibraryShown && opens === null)) return false;
      onOpenBook(documentId);
      return true;
    },
    onAdded: (books) => {
      const news = addedPdfs(books);
      setAdded((last) => ({ ...news, id: (last?.id ?? 0) + 1 }));
      announce(addedNewsText(news));
    },
  }));

  useEffect(() => {
    if (toBeShownRef.current === null || isAsked) return;
    onShowBook(toBeShownRef.current);
    toBeShownRef.current = null;
  }, [isAsked, onShowBook]);

  const [lastBookOnScreen, setLastBookOnScreen] = useState(bookOnScreen);
  if (lastBookOnScreen !== bookOnScreen) {
    setLastBookOnScreen(bookOnScreen);
    if (added !== null && added.documentId === bookOnScreen) setAdded(null);
  }

  // What the library told is over once the reader leaves it.
  const wasLibraryShownRef = useRef(isLibraryShown);
  useLayoutEffect(() => {
    if (wasLibraryShownRef.current === isLibraryShown) return;
    wasLibraryShownRef.current = isLibraryShown;
    if (!isLibraryShown) queue.clearReport();
  }, [isLibraryShown, queue]);

  const addFiles = useCallback((files: readonly File[], options?: AddOptions) => queue.add(files.map(pdfFileSource), options), [queue]);
  /** What failed was told, and with it that the others came in. */
  const dismissCard = useCallback(() => {
    setIsCardDismissed(true);
    if (state.phase === 'ended') setAdded(null);
  }, [state.phase]);

  const dismissAdded = useCallback((id: number) => setAdded((last) => (last?.id === id ? null : last)), []);

  const hasNews = state.phase === 'importing' || state.phase === 'ended';
  const card = hasNews && !isLibraryShown && !isCardDismissed ? state : null;
  return { state, card, dismissCard, added, dismissAdded, add: queue.add, addFiles, dismissReport: queue.clearReport, skip: queue.skip, cancelAll: queue.cancelAll, libraryVersion };
};
