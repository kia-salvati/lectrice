import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useAnnounce } from '../components/Announcer/useAnnounce';
import { MAX_FILES_AT_ONCE } from '../config/constants';
import type { DocumentId } from '../types/document';
import { addedText } from '../utils/importQueueText';
import { IDLE, createImportQueue } from './importQueue';
import type { ImportQueue, ImportState } from './importQueue';
import { pdfFileSource } from './pdfFileSource';

export type ImportCardState = Extract<ImportState, { phase: 'importing' | 'ended' }>;

interface UseImportQueueArgs {
  /** The library is on screen: it shows the queue itself, and a single book opens when it is ready. */
  isLibraryShown: boolean;
  onOpenBook: (documentId: DocumentId) => void;
  onBookAdded?: (documentId: DocumentId) => void;
}

export interface Imports extends Pick<ImportQueue, 'add' | 'skip' | 'cancelAll'> {
  state: ImportState;
  /** What another page than the library should tell about the queue; null when there is nothing, or it was dismissed. */
  card: ImportCardState | null;
  dismissCard: () => void;
  addFiles: (files: readonly File[], onNothingAdded?: () => void) => void;
  /** Another number means the list of books may have changed. */
  libraryVersion: number;
}

/** The PDFs being added. It lives above the pages, so the queue goes on while a book is open. */
export const useImportQueue = ({ isLibraryShown, onOpenBook, onBookAdded }: UseImportQueueArgs): Imports => {
  const announce = useAnnounce();
  const [state, setState] = useState<ImportState>(IDLE);
  const [libraryVersion, setLibraryVersion] = useState(0);
  const [isCardDismissed, setIsCardDismissed] = useState(false);
  const [queue] = useState(() => createImportQueue(MAX_FILES_AT_ONCE));

  // After every render, so the queue always calls the functions of the page that is shown now.
  useEffect(() => queue.listen({
    onState: (next) => {
      setState(next);
      // A dismissed card comes back for a new run and for what its end has to tell.
      if (next.phase !== 'importing' || next.number === 1) setIsCardDismissed(false);
    },
    onLibraryChanged: (added) => {
      setLibraryVersion((version) => version + 1);
      if (added !== null) onBookAdded?.(added);
    },
    openBook: (documentId) => {
      if (isLibraryShown) onOpenBook(documentId);
      return isLibraryShown;
    },
    onEnded: ({ added, total }) => {
      if (total > 1 && added > 0) announce(addedText(added));
    },
  }));

  // What the library told is over once the reader leaves it.
  const wasLibraryShownRef = useRef(isLibraryShown);
  useLayoutEffect(() => {
    if (wasLibraryShownRef.current === isLibraryShown) return;
    wasLibraryShownRef.current = isLibraryShown;
    if (!isLibraryShown) queue.clearReport();
  }, [isLibraryShown, queue]);

  const addFiles = useCallback((files: readonly File[], onNothingAdded?: () => void) => queue.add(files.map(pdfFileSource), onNothingAdded), [queue]);
  const dismissCard = useCallback(() => setIsCardDismissed(true), []);

  const hasNews = state.phase === 'importing' || state.phase === 'ended';
  const card = hasNews && !isLibraryShown && !isCardDismissed ? state : null;
  return { state, card, dismissCard, add: queue.add, addFiles, skip: queue.skip, cancelAll: queue.cancelAll, libraryVersion };
};
