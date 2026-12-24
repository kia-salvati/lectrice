import { createPortal } from 'react-dom';
import { BackLine } from '../../components/ChaptersPanel/BackLine';
import { BookmarkList } from '../../components/ChaptersPanel/BookmarkList';
import { ChaptersRail } from '../../components/ChaptersPanel/ChaptersRail';
import { ChaptersSheet } from '../../components/ChaptersPanel/ChaptersSheet';
import { FoundList } from '../../components/ChaptersPanel/FoundList';
import { ListIcon } from '../../components/icons/icons';
import { StripButton, StripSeparator } from '../../components/ReaderStrip/StripButton';
import type { Bookmarks } from '../../hooks/useBookmarks';
import type { BookSearch } from '../../hooks/useBookSearch';
import type { ChaptersPanel } from '../../hooks/useChaptersPanel';
import type { Bookmark } from '../../types/api';
import type { TocEntry } from '../../types/document';
import type { BookmarkedText } from '../../utils/bookmarkText';
import type { TocLocation, TocNode } from '../../utils/toc';

interface ReaderChaptersProps {
  sheetId: string;
  /** The place for "Chapters" in the strip. */
  stripSlot: HTMLElement | null;
  chapters: ChaptersPanel;
  bookTitle: string;
  toc: readonly TocEntry[];
  tree: readonly TocNode[];
  sentenceCount: number;
  currentSentenceId: number | null;
  location: TocLocation | null;
  pageLabelOf: (pageIndex: number) => string;
  search: BookSearch;
  bookmarks: Bookmarks;
  bookmarkTexts: ReadonlyMap<number, BookmarkedText>;
  /** "Note…" of a bookmark. */
  onOpenNote: (bookmark: Bookmark) => void;
  /** "p. 37" while there is a way back after a jump. */
  backPageText: string | null;
  onBack: () => void;
  onSelect: (sentenceId: number) => void;
  /** A place in the text, which may be one that isn't read aloud: it is shown itself then. */
  onSelectFound: (sentenceId: number) => void;
}

/** How many bookmarks are shown before "Show all". */
const RAIL_BOOKMARKS = 5;
const SHEET_BOOKMARKS = 3;

/** The one panel for finding things in the book (words, bookmarks, chapters): the rail in a wide window, else the sheet, which closes after a choice. */
export const ReaderChapters = ({ sheetId, stripSlot, chapters, search, bookmarks, bookmarkTexts, onOpenNote, backPageText, onBack, onSelect, onSelectFound, ...toc }: ReaderChaptersProps) => {
  /** The lists of one panel. `leave` runs after every choice. */
  const contents = (shownBookmarks: number, leave: () => void) => {
    const choosing = <Args extends unknown[]>(choose: (...args: Args) => void) => (...args: Args) => {
      choose(...args);
      leave();
    };
    return {
      search,
      focusRequest: chapters.focusRequest,
      onSelect: choosing(onSelect),
      backLine: backPageText && <BackLine pageText={backPageText} onBack={choosing(onBack)} />,
      bookmarkList: <BookmarkList bookmarks={bookmarks} texts={bookmarkTexts} shownAtFirst={shownBookmarks} pageLabelOf={toc.pageLabelOf} onSelect={choosing(onSelectFound)} onNote={choosing(onOpenNote)} />,
      foundList: <FoundList search={search} toc={toc.toc} currentSentenceId={toc.currentSentenceId} pageLabelOf={toc.pageLabelOf} onSelect={choosing(onSelectFound)} />,
    };
  };

  return (
    <>
      {chapters.railShown && <ChaptersRail {...toc} {...contents(RAIL_BOOKMARKS, () => {})} onClose={chapters.closeRail} onLeave={chapters.returnFocus} />}
      {chapters.railClosed && stripSlot && createPortal(<><StripSeparator /><StripButton icon={<ListIcon />} label="Show the chapters" onPress={chapters.openRail}>Chapters</StripButton></>, stripSlot)}
      {chapters.isSheetOpen && <ChaptersSheet key={String(chapters.isSheetModal)} id={sheetId} {...toc} {...contents(SHEET_BOOKMARKS, chapters.closeSheet)} isModal={chapters.isSheetModal} onClose={chapters.closeSheet} />}
    </>
  );
};
