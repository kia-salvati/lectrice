import { api } from '../api';
import { toAppError } from '../api/errors';
import { parseRoute } from '../config/routes';
import type { DocumentId } from '../types/document';
import { rememberGoingsOn, rememberedGoingsOn, rememberedHeardBook, sayGoodbye } from './heardBookMemory';
import type { LastSign } from './heardBookMemory';
import { goingOnAfterEnd } from './heardBookRules';
import { bringBack, broughtBack, hasTextOf, leaveScreenOfBefore, replaceText } from './playerStore';

const goesOnByItself = (lastSign: LastSign | null): boolean => {
  const goingsOn = goingOnAfterEnd(lastSign, rememberedGoingsOn(), Date.now());
  return goingsOn !== null && rememberGoingsOn(goingsOn);
};

interface BringBackArgs {
  /** Only there a page without a goodbye is one whose process ended: a browser also copies what the window kept into a doubled tab, or brings it back days later. */
  isInShell: boolean;
}

/**
 * After a reload the book that was heard is in the player again, paused, whatever the screen shows. After an end of the page's process its sleep timer
 * runs on, and if it was being read, the reading goes on by itself.
 */
export const bringBackHeardBook = ({ isInShell }: BringBackArgs): void => {
  window.addEventListener('pagehide', sayGoodbye);
  const kept = rememberedHeardBook();
  if (kept === null) return;
  const remembered = isInShell ? kept : { ...kept, lastSign: null };
  const route = parseRoute(window.location.hash);
  // Its own page loads it already.
  const isShown = route.name === 'reader' && route.documentId === remembered.documentId;
  bringBack(remembered, { isOnItsWay: !isShown, goesOn: goesOnByItself(remembered.lastSign) });
  window.addEventListener('hashchange', leaveScreenOfBefore, { once: true });
  if (isShown) return;
  api.getDocument(remembered.documentId).then(broughtBack, (cause: unknown) => {
    console.warn('The heard book could not be opened again', toAppError(cause).name);
    broughtBack(null);
  });
};

/** The server has another text of this book than the page. */
export const readAgain = (documentId: DocumentId): Promise<void> => api.getDocument(documentId).then(replaceText);

/** A book came into the library. If somebody has it before them, or may go back to it, its text may have been made again: a damaged book is repaired that way. */
export const readBookAgain = (added: DocumentId): void => {
  if (!hasTextOf(added)) return;
  readAgain(added).catch((cause: unknown) => console.warn('The book could not be read again', toAppError(cause).name));
};
