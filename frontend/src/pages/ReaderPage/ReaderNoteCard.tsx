import { NoteCard, NoteDialog } from '../../components/NoteCard/NoteCard';
import type { NoteCardState, NoteCard as Notes } from '../../hooks/useNoteCard';
import type { BookmarkedText } from '../../utils/bookmarkText';

interface ReaderNoteCardProps {
  card: NoteCardState;
  notes: Notes;
  /** The note as it is kept; null without one. */
  note: string | null;
  /** Where its sentence stands; undefined and empty for one that this text doesn't have. */
  text: BookmarkedText | undefined;
  pageText: string;
  onFieldFocus: () => void;
}

/** The open card: in the text beside its sentence, or as a dialog. It is always seen, because the reading waits for it. */
export const ReaderNoteCard = ({ card, notes, note, text, pageText, onFieldFocus }: ReaderNoteCardProps) => {
  const shared = { card, note, pageText, onWrite: notes.write, onFieldFocus, onEdit: notes.edit, onClose: notes.close, onRemove: notes.removeBookmark };
  return card.place === 'dialog' || text === undefined ? <NoteDialog {...shared} /> : <NoteCard key={card.sentenceId} blockIndex={text.blockIndex} {...shared} />;
};
