import type { DocumentId } from '../types/document';
import type { GoingsOn, LastSign } from './heardBookMemory';

/** What the heard book does. `waiting`: for a note that is being written or a voice sample; it goes on by itself. */
export type HeardState = 'paused' | 'preparing' | 'playing' | 'waiting' | 'finished';

export interface Heard {
  documentId: DocumentId;
  state: HeardState;
  /** Since the app started. */
  wasPlayed: boolean;
}

/** The book that had to give way to another one. */
export interface LeftBook {
  documentId: DocumentId;
  /** What "Go back to it" does. */
  playsAgain: boolean;
}

const IS_LISTENED_TO: Record<HeardState, boolean> = { paused: false, preparing: true, playing: true, waiting: true, finished: false };

/** Whether the heard book stays the heard one when this book is opened: nobody is interrupted by a look at another book. (`shared-cases/heard-book.json`) */
export const staysHeard = (heard: Heard | null, opened: DocumentId): boolean => heard !== null && (heard.documentId === opened || IS_LISTENED_TO[heard.state]);

/** Another book is listened to from now on. The one before is worth a message, unless nobody had begun to listen to it. */
export const leftBehind = (heard: Heard | null): LeftBook | null => {
  if (heard === null) return null;
  const playsAgain = IS_LISTENED_TO[heard.state];
  return playsAgain || heard.wasPlayed ? { documentId: heard.documentId, playsAgain } : null;
};

/** Later nobody expects a voice any more: the computer slept, or the page hung until somebody came. Longer than any sentence and the shell's patience with a page that hangs. */
const STILL_LISTENS_MS = 2 * 60_000;
/**
 * It may be the reading that ends the page. The shell loads it again three times in a row and then gives it up (`page_recovery.rs` in the desktop app),
 * so the third time it must come back quiet: a page that is paused can still be used.
 */
const MAX_GOINGS_ON = 2;
/** As in the shell: whoever lived for so long starts anew. */
const SOUND_AFTER_MS = 5 * 60_000;

/** The page is back after its process ended. Null: the reading waits for Play. Else it goes on by itself, and this is how often it has now. */
export const goingOnAfterEnd = (lastSign: LastSign | null, before: GoingsOn, now: number): GoingsOn | null => {
  if (lastSign === null || !lastSign.isRead) return null;
  const silentMs = now - lastSign.at;
  if (silentMs < 0 || silentMs > STILL_LISTENS_MS) return null;
  const count = now - before.lastAt >= SOUND_AFTER_MS ? 0 : before.count;
  return count < MAX_GOINGS_ON ? { count: count + 1, lastAt: now } : null;
};
