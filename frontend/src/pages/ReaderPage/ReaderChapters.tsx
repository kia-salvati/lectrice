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
import type { FoundSteps } from '../../hooks/useFoundSteps';
import type { Bookmark } from '../../types/api';
import type { TocEntry } from '../../types/document';
import type { BookmarkedText } from '../../utils/bookmarkText';
import type { TocLocation, TocNode } from '../../utils/toc';

interface ReaderChaptersProps {
  sheetId: string;
  /** The place for "Chapters" in the strip. */
  stripSlot: HTMLElement | null;
  /** Else the pill, which has a button for the chapters, is another book's. */
  isHeard: boolean;
  chapters: ChaptersPanel;
  bookTitle: string;
  toc: readonly TocEntry[];
  tree: readonly TocNode[];
  sentenceCount: number;
  currentSentenceId: number | null;
  location: TocLocation | null;
  pageLabelOf: (pageIndex: number) => string;
  search: BookSearch;
  steps: FoundSteps;
  bookmarks: Bookmarks;
  bookmarkTexts: ReadonlyMap<number, BookmarkedText>;
  /** "Note…" of a bookmark. */
  onOpenNote: (bookmark: Bookmark) => void;
  /** "p. 37" while there is a way back after a jump. */
  backPageText: string | null;
  onBack: () => void;
  onSelect: (sentenceId: number) => void;
  /** It may be at a sentence that isn't read aloud, which is shown itself then. */
  onSelectBookmark: (sentenceId: number) => void;
}

/** How many bookmarks are shown before "Show all". */
const RAIL_BOOKMARKS = 5;
const SHEET_BOOKMARKS = 3;

/** The one panel for finding things in the book (words, bookmarks, chapters): the rail in a wide window, else the sheet, which closes after a choice. For a place in the text it only folds. */
export const ReaderChapters = ({ sheetId, stripSlot, isHeard, chapters, search, steps, bookmarks, bookmarkTexts, onOpenNote, backPageText, onBack, onSelect, onSelectBookmark, ...toc }: ReaderChaptersProps) => {
  /** The lists of one panel. `leave` runs after every choice. */
  const contents = (shownBookmarks: number, leave: () => void) => {
    const choosing = <Args extends unknown[]>(choose: (...args: Args) => void) => (...args: Args) => {
      choose(...args);
      leave();
    };
    return {
      search,
      steps,
      focusRequest: chapters.focusRequest,
      onSelect: choosing(onSelect),
      backLine: backPageText && <BackLine pageText={backPageText} onBack={choosing(onBack)} />,
      bookmarkList: <BookmarkList bookmarks={bookmarks} texts={bookmarkTexts} shownAtFirst={shownBookmarks} pageLabelOf={toc.pageLabelOf} onSelect={choosing(onSelectBookmark)} onNote={choosing(onOpenNote)} />,
      foundList: <FoundList search={search} steps={steps} toc={toc.toc} pageLabelOf={toc.pageLabelOf} onSelect={choosing(onSelectBookmark)} />,
    };
  };

  const stripButton = () => {
    if (chapters.railClosed) return <StripButton icon={<ListIcon />} label="Show the chapters" onPress={chapters.openRail}>Chapters</StripButton>;
    return !isHeard && !chapters.railShown && <StripButton icon={<ListIcon />} label="Chapters" panel={{ id: sheetId, isOpen: chapters.isSheetOpen }} opensChapters onPress={chapters.toggleWithKey}>Chapters</StripButton>;
  };
  const buttonInStrip = stripButton();

  return (
    <>
      {chapters.railShown && <ChaptersRail {...toc} {...contents(RAIL_BOOKMARKS, () => {})} onClose={chapters.closeRail} onLeave={chapters.returnFocus} />}
      {buttonInStrip && stripSlot && createPortal(<><StripSeparator />{buttonInStrip}</>, stripSlot)}
      {chapters.isSheetOpen && <ChaptersSheet key={String(chapters.isSheetModal)} id={sheetId} {...toc} {...contents(SHEET_BOOKMARKS, chapters.closeSheet)} isModal={chapters.isSheetModal} onClose={chapters.closeSheet} />}
    </>
  );
};
