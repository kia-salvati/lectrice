import { useLayoutEffect, useRef, useState } from 'react';
import type { NoteCardState } from '../../hooks/useNoteCard';
import controls from '../../styles/controls.module.css';
import { BookmarkIcon, CloseIcon } from '../icons/icons';
import { ModalDialog } from '../ModalDialog/ModalDialog';
import { ScrollBox } from '../ScrollBox/ScrollBox';
import { NoteField } from './NoteField';
import styles from './NoteCard.module.css';
import { usePlacedCard } from './usePlacedCard';

interface NoteCardProps {
  card: NoteCardState;
  /** The note as it is kept; null without one. */
  note: string | null;
  /** "p. 265"; empty for a note whose sentence isn't in the text any more. */
  pageText: string;
  onWrite: (text: string) => void;
  /** The cursor is in the field. */
  onFieldFocus: () => void;
  onEdit: () => void;
  onClose: () => void;
  onRemove: () => void;
}

/** Escape and Ctrl + Enter save and close; while an input method is composing, keys are its own. */
const isClosingKey = (event: React.KeyboardEvent): boolean => event.key === 'Escape' || (event.key === 'Enter' && (event.ctrlKey || event.metaKey));
const isComposing = (event: React.KeyboardEvent): boolean => event.nativeEvent.isComposing || event.keyCode === 229;

const NoteBody = ({ card, note, onWrite, onFieldFocus }: Pick<NoteCardProps, 'card' | 'note' | 'onWrite' | 'onFieldFocus'>) => (
  <div className={styles.body}>
    {card.isWriting
      ? <NoteField startText={card.startText} problem={card.problem} isReadOnly={card.isClosing} onWrite={onWrite} onFocus={onFieldFocus} />
      : <ScrollBox className={styles.note} tabIndex={0} role="group" aria-label="Note"><p dir="auto">{note}</p></ScrollBox>}
  </div>
);

const NoteActions = ({ card, onEdit, onClose, onRemove }: Pick<NoteCardProps, 'card' | 'onEdit' | 'onClose' | 'onRemove'>) => (
  <>
    <button type="button" className={styles.remove} onClick={onRemove}>Remove bookmark</button>
    {card.isWriting
      ? <button type="button" className={`${controls.button} ${controls.primary}`} title="Ctrl + Enter" onClick={onClose}>Done</button>
      : <button type="button" className={controls.button} onClick={onEdit}>Edit</button>}
  </>
);

/** B4.1-A: a bookmark's card under its sentence. Not modal: the text can be scrolled and read while it is open. It is rendered inside the article. */
export const NoteCard = ({ blockIndex, ...props }: NoteCardProps & { blockIndex: number }) => {
  const { card, note, pageText, onClose } = props;
  const cardRef = useRef<HTMLDivElement>(null);
  usePlacedCard(cardRef, card.sentenceId, blockIndex);

  // The field takes the focus from the card. Afterwards it goes back to where it was.
  const [opener] = useState(() => document.activeElement);
  useLayoutEffect(() => {
    cardRef.current?.focus({ preventScroll: true });
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus({ preventScroll: true });
    };
  }, [opener]);

  const handleKeyDown = (event: React.KeyboardEvent) => {
    if (isComposing(event)) {
      event.stopPropagation();
      return;
    }
    if (!isClosingKey(event)) return;
    event.preventDefault();
    event.stopPropagation();
    onClose();
  };

  return (
    <div ref={cardRef} className={styles.card} role="dialog" aria-label={`Bookmark, ${pageText}`} tabIndex={-1} data-note-card data-own-scroll data-aside onKeyDown={handleKeyDown}>
      <div className={styles.head}>
        <BookmarkIcon isFilled hasNote={note !== null} size={18} />
        <span>Bookmark · {pageText}</span>
        <button type="button" className={styles.close} aria-label="Close" title="Close (Esc)" onClick={onClose}><CloseIcon /></button>
      </div>
      <NoteBody {...props} />
      <div className={styles.foot}><NoteActions {...props} /></div>
    </div>
  );
};

/** The same card in the middle of the window, opened from the list: the book behind it doesn't move. */
export const NoteDialog = (props: NoteCardProps) => (
  <ModalDialog title={props.pageText === '' ? 'Bookmark' : `Bookmark · ${props.pageText}`} onClose={props.onClose} footer={<div className={`${styles.foot} ${styles.wideFoot}`}><NoteActions {...props} /></div>}>
    <div onKeyDown={(event) => {
      if (event.key !== 'Escape' && isClosingKey(event) && !isComposing(event)) props.onClose();
    }}><NoteBody {...props} /></div>
  </ModalDialog>
);
