import { useState } from 'react';
import controls from '../../styles/controls.module.css';
import type { Bookmarks } from '../../hooks/useBookmarks';
import type { Bookmark } from '../../types/api';
import { firstWordsOf } from '../../utils/bookmarkText';
import type { BookmarkedText } from '../../utils/bookmarkText';
import { formatPageMarker } from '../../utils/pages';
import { BookmarkIcon, EditIcon, MoreIcon, TrashIcon } from '../icons/icons';
import { Menu } from '../Menu/Menu';
import styles from './BookmarkList.module.css';
import panel from './ChaptersPanel.module.css';

interface BookmarkListProps {
  bookmarks: Bookmarks;
  texts: ReadonlyMap<number, BookmarkedText>;
  /** More than these fold behind "Show all". */
  shownAtFirst: number;
  pageLabelOf: (pageIndex: number) => string;
  onSelect: (sentenceId: number) => void;
  onNote: (bookmark: Bookmark) => void;
}

/** F8-A: the saved places above the chapters, in the order of the book. A note comes first, the words of its sentence under it. */
export const BookmarkList = ({ bookmarks: { items, deleted, removeInList, undoInList }, texts, shownAtFirst, pageLabelOf, onSelect, onNote }: BookmarkListProps) => {
  const [showsAll, setShowsAll] = useState(false);
  const lines = deleted === null ? items : [...items, deleted].sort((a, b) => a.sentenceId - b.sentenceId);
  if (lines.length === 0) return null;
  const shown = showsAll ? lines : lines.slice(0, shownAtFirst);

  return (
    <section aria-label="Bookmarks" className={styles.bookmarks}>
      <h3 className={panel.group}>Bookmarks · {items.length}</h3>
      <ul className={panel.list}>
        {shown.map((bookmark) => {
          if (bookmark === deleted) return <li key={bookmark.sentenceId} className={styles.deleted}><span>Bookmark deleted</span><button type="button" className={controls.button} onClick={undoInList}>Undo</button></li>;
          const text = texts.get(bookmark.sentenceId);
          const firstWords = text?.firstWords ?? 'Bookmark';
          const { note } = bookmark;
          const pageLabel = text === undefined ? '' : pageLabelOf(text.pageIndex);
          return (
            <li key={bookmark.sentenceId} className={styles.row} data-panel-line>
              <button type="button" className={styles.text} data-panel-row onClick={() => onSelect(bookmark.sentenceId)}>
                <BookmarkIcon isFilled hasNote={note !== undefined} />
                {note === undefined
                  ? <span className={styles.words}>{firstWords}</span>
                  : <span className={styles.noted}><span className={styles.note} dir="auto">{note}</span><span className={styles.under}>{firstWords}</span></span>}
                <span className={panel.srOnly}>, page {pageLabel}</span>
              </button>
              <span className={styles.page} aria-hidden="true">{pageLabel && formatPageMarker(pageLabel)}</span>
              <Menu buttonClass={styles.more} buttonLabel={`More for bookmark “${note === undefined ? firstWords : firstWordsOf(note)}”`} title="More" align="right" items={[{ label: 'Note…', icon: <EditIcon />, onPick: () => onNote(bookmark) }, { label: 'Delete', icon: <TrashIcon />, danger: true, onPick: () => removeInList(bookmark) }]}><MoreIcon /></Menu>
            </li>
          );
        })}
      </ul>
      {lines.length > shownAtFirst && <button type="button" className={styles.all} aria-expanded={showsAll} onClick={() => setShowsAll(!showsAll)}>{showsAll ? 'Show fewer' : `Show all ${lines.length}`}</button>}
    </section>
  );
};
