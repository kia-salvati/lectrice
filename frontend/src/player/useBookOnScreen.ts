import { useLayoutEffect, useState } from 'react';
import { useDocument } from '../hooks/useDocument';
import type { DocumentLoad } from '../hooks/useDocument';
import type { DocumentId, OpenedDocument } from '../types/document';
import { heardDocument, showBook, usePlayer } from './playerStore';

/** The book of a page. `book` comes with its name and place of now, and only once the player has decided whether it is heard: the text of a long book is drawn once, after that. */
export const useBookOnScreen = (documentId: DocumentId): { load: DocumentLoad; book: OpenedDocument | null } => {
  const [atHand] = useState(() => heardDocument(documentId));
  const load = useDocument(documentId, atHand);
  const { document: loaded } = load;
  // In the same frame, so that nothing is drawn in between.
  useLayoutEffect(() => (loaded === null ? undefined : showBook(loaded)), [loaded]);
  const book = usePlayer(({ shown }) => (shown?.id === documentId ? shown : null));
  const isDecided = usePlayer(({ heard, playback }) => heard?.document.id !== documentId || playback !== null);
  // Later it stays on the screen whatever happens in the player.
  const [isReady, setIsReady] = useState(false);
  if (book !== null && isDecided && !isReady) setIsReady(true);
  return { load, book: isReady ? book : null };
};
