import type { BookmarkMessage as Message } from '../../hooks/useNoteCard';
import { BookmarkIcon, TrashIcon } from '../icons/icons';
import { heldHandlers } from '../PillOffers/heldHandlers';
import styles from './BookmarkMessage.module.css';

interface BookmarkMessageProps {
  kind: Message['kind'];
  onAddNote: () => void;
  onUndo: () => void;
  onHeldChange: (held: boolean) => void;
}

const LOOK: Record<Message['kind'], { icon: React.ReactNode; text: string }> = {
  bookmarked: { icon: <BookmarkIcon isFilled />, text: 'Bookmarked' },
  noteSaved: { icon: <BookmarkIcon isFilled hasNote />, text: 'Note saved' },
  deleted: { icon: <TrashIcon size={16} />, text: 'Bookmark deleted' },
};

/** B4.1-A: what was just done, for a few seconds. A screen reader hears it from the announcer. */
export const BookmarkMessage = ({ kind, onAddNote, onUndo, onHeldChange }: BookmarkMessageProps) => {
  const { icon, text } = LOOK[kind];
  return (
    <div className={styles.message} role="group" aria-label={text} {...heldHandlers(onHeldChange)}>
      {icon}
      <span className={styles.text}>{text}</span>
      {kind === 'bookmarked' && <button type="button" className={styles.action} onClick={onAddNote}>Add a note</button>}
      <button type="button" className={styles.action} onClick={onUndo}>Undo</button>
    </div>
  );
};
