import type { DocumentId } from '../types/document';
import { MAX_SLEEP_MINUTES } from '../utils/sleepTimer';
import type { SleepChoice } from '../utils/sleepTimer';

/** What the heard book did when the page was last heard of. */
export interface LastSign {
  /** As `Date.now()` says it. */
  at: number;
  /** It was read aloud, or about to be. Not while it waited for a note or a voice sample. */
  isRead: boolean;
  sleep: { choice: SleepChoice; playedMs: number };
}

export interface RememberedBook {
  documentId: DocumentId;
  wasPlayed: boolean;
  /** Null: the page said goodbye. Its process didn't end by itself. */
  lastSign: LastSign | null;
}

/** How often in a row the reading went on by itself after an end of the page, and when it last did. */
export interface GoingsOn { count: number; lastAt: number; }
const NO_GOINGS_ON: GoingsOn = { count: 0, lastAt: 0 };

/** Of this window only and gone with it: after a start of the app no book is heard. */
const HEARD_BOOK_KEY = 'lectrice.heardBook';
const GOINGS_ON_KEY = 'lectrice.goingsOn';

/** For a page that is loaded again, also after its process died. Null: no book is heard. */
export const rememberHeardBook = (book: RememberedBook | null): void => {
  try {
    if (book === null) sessionStorage.removeItem(HEARD_BOOK_KEY);
    else sessionStorage.setItem(HEARD_BOOK_KEY, JSON.stringify(book));
  } catch (cause) {
    console.warn('The heard book is not remembered for a reload', cause);
  }
};

const isCount = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value) && value >= 0;
const isSleepChoice = (value: unknown): value is SleepChoice => value === 'off' || value === 'chapter' || (Number.isInteger(value) && isCount(value) && value >= 1 && value <= MAX_SLEEP_MINUTES);

const toLastSign = (stored: Partial<LastSign> | null | undefined): LastSign | null => {
  const { choice, playedMs } = stored?.sleep ?? {};
  return isCount(stored?.at) && isSleepChoice(choice) && isCount(playedMs) ? { at: stored.at, isRead: stored.isRead === true, sleep: { choice, playedMs } } : null;
};

export const rememberedHeardBook = (): RememberedBook | null => {
  try {
    const stored = JSON.parse(sessionStorage.getItem(HEARD_BOOK_KEY) ?? 'null') as Partial<RememberedBook> | null;
    return typeof stored?.documentId === 'string' ? { documentId: stored.documentId, wasPlayed: stored.wasPlayed === true, lastSign: toLastSign(stored.lastSign) } : null;
  } catch {
    return null;
  }
};

/** The page goes because somebody wants it to. */
export const sayGoodbye = (): void => {
  const book = rememberedHeardBook();
  if (book !== null) rememberHeardBook({ ...book, lastSign: null });
};

export const rememberedGoingsOn = (): GoingsOn => {
  try {
    const stored = JSON.parse(sessionStorage.getItem(GOINGS_ON_KEY) ?? 'null') as Partial<GoingsOn> | null;
    return isCount(stored?.count) && isCount(stored.lastAt) ? { count: stored.count, lastAt: stored.lastAt } : NO_GOINGS_ON;
  } catch {
    return NO_GOINGS_ON;
  }
};

/** False: it can't be kept, so nobody could tell how often it was. */
export const rememberGoingsOn = (goingsOn: GoingsOn): boolean => {
  try {
    sessionStorage.setItem(GOINGS_ON_KEY, JSON.stringify(goingsOn));
    return true;
  } catch {
    return false;
  }
};
