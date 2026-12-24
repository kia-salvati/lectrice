import { NoteCard, NoteDialog } from '../../components/NoteCard/NoteCard';
import type { NoteCardState, NoteCard as Notes } from '../../hooks/useNoteCard';
import type { BookmarkedText } from '../../utils/bookmarkText';

interface ReaderNoteCardProps {
  card: NoteCardState;
  notes: Notes;
  /** The note as it is kept; null without one. */
  note: string | null;
  /** Where its sentence stands. */
  text: BookmarkedText;
  pageText: string;
  onFieldFocus: () => void;
}

/** The open card: in the text beside its sentence, or as a dialog. */
export const ReaderNoteCard = ({ card, notes, note, text, pageText, onFieldFocus }: ReaderNoteCardProps) => {
  const shared = { card, note, pageText, onWrite: notes.write, onFieldFocus, onEdit: notes.edit, onClose: notes.close, onRemove: notes.removeBookmark };
  return card.place === 'dialog' ? <NoteDialog {...shared} /> : <NoteCard key={card.sentenceId} blockIndex={text.blockIndex} {...shared} />;
};
