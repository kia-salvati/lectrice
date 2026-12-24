import type { SignState } from '../../utils/bookmarkText';
import { BookmarkIcon } from '../icons/icons';
import styles from './BookmarkSign.module.css';

interface SignLook { className: string; label: string; title: string; }

const LOOK: Record<SignState, SignLook> = {
  empty: { className: styles.sign, label: 'Bookmark this sentence', title: 'Bookmark this sentence' },
  saved: { className: `${styles.sign} ${styles.saved}`, label: 'Bookmark, open', title: 'Bookmark' },
  noted: { className: `${styles.sign} ${styles.saved}`, label: 'Bookmark with a note, open', title: 'Note' },
};

/**
 * B3.1-A: the sign in the free edge at the right, level with the line its sentence starts in. Every saved sentence has one,
 * and the one that is read. The article hears a press by `data-bookmark-of`. Not a Tab stop, or a book would have hundreds of
 * them and the one that is read would lose the focus with every sentence: the keyboard's way is B, or "Bookmark" in the ⋯ panel.
 */
export const BookmarkSign = ({ sentenceId, state }: { sentenceId: number; state: SignState }) => {
  const { className, label, title } = LOOK[state];
  return <button type="button" tabIndex={-1} className={className} data-bookmark-of={sentenceId} data-sign={state} aria-label={label} title={title}><BookmarkIcon size={18} isFilled={state !== 'empty'} hasNote={state === 'noted'} /></button>;
};
