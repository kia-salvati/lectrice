import { useRef } from 'react';
import type { CleanDocument, ReadAloud } from '../../types/document';
import type { PageMarkerPlan } from '../../utils/pages';
import { sectionOf } from '../../utils/textSections';
import styles from './ReadingView.module.css';
import { TextSection } from './TextSection';
import { useFoundMarks } from './useFoundMarks';
import type { PlaceInBlock } from './useFoundMarks';
import { useSectionedText } from './useSectionedText';

interface ReadingViewProps {
  document: CleanDocument;
  /** It is the book in the player. */
  isHeard: boolean;
  /** The panel for the look of the page is open: the text makes room for it, as far as it needn't get narrower. */
  isBesidePanel: boolean;
  activeSentenceId: number | null;
  activeBlockIndex: number | null;
  /** A sentence that was pressed and is not read yet: it looks as if it were. */
  marked: { sentenceId: number; blockIndex: number } | null;
  isPreparing: boolean;
  /** Blocks that somebody looks for on the page right after this: the place in the book, an open card. */
  neededBlocks: readonly number[];
  readAloud: ReadAloud;
  /** Block index → its bookmarked sentences (`marksByBlock`). */
  bookmarkMarks: ReadonlyMap<number, string>;
  /** The words to underline, as the search compares them; empty for none. */
  foundQuery: string;
  /** The place found that is shown. */
  foundHere: PlaceInBlock | null;
  markers: PageMarkerPlan;
  pageLabels: ReadonlyMap<number, string>;
  /** The mouse button goes down on the text, for the how manieth time in a row. */
  onPressBegins: (clickCount: number) => void;
  /** One press, which may be the first of two. Any sentence id; playback resolves it onto the current order. */
  onSentenceSelect: (sentenceId: number) => void;
  /** A press on a page number, or on "See page" beside a missing picture. */
  onPageSelect: (pageIndex: number) => void;
  /** A press on a bookmark sign. */
  onSignPress: (sentenceId: number) => void;
  /** A click on a code or table box. */
  onBlockSelect: (blockIndex: number) => void;
  /** The open card of a bookmark: it moves with the text. */
  children?: React.ReactNode;
}

const signOf = ({ target }: React.MouseEvent): HTMLElement | null => (target instanceof Element ? target.closest<HTMLElement>('[data-bookmark-of]') : null);

/** With the voice that near, the whole text changes at the press, and nothing is left to be drawn when the voice moves. */
const NEAR_SECTIONS = 1;

/** The article. One delegated click handler instead of one per sentence. */
export const ReadingView = ({ document, isHeard, isBesidePanel, activeSentenceId, activeBlockIndex, marked, isPreparing, neededBlocks, readAloud, bookmarkMarks, foundQuery, foundHere, markers, pageLabels, onPressBegins, onSentenceSelect, onPageSelect, onSignPress, onBlockSelect, children }: ReadingViewProps) => {
  const articleRef = useRef<HTMLElement>(null);
  const { sections, built } = useSectionedText(articleRef, document.blocks, neededBlocks, isHeard);
  useFoundMarks(articleRef, foundQuery, foundHere);
  const markedSection = marked === null ? -1 : sectionOf(sections, marked.blockIndex);
  /** Far away only the pressed sentence is marked: all that lies between looks as before until the voice moves. */
  const isMarkedNear = marked !== null && activeBlockIndex !== null && Math.abs(sectionOf(sections, activeBlockIndex) - markedSection) <= NEAR_SECTIONS;
  const voice = { sentenceId: activeSentenceId, blockIndex: activeBlockIndex };
  const read = isMarkedNear ? marked : voice;

  const handleClick = (event: React.MouseEvent<HTMLElement>) => {
    if (!(event.target instanceof Element) || event.target.closest('[data-note-card]')) return;
    const page = event.target.closest('[data-page-index]');
    if (page instanceof HTMLElement) {
      onPageSelect(Number(page.dataset.pageIndex));
      return;
    }
    const sign = signOf(event);
    if (sign) {
      onSignPress(Number(sign.dataset.bookmarkOf));
      return;
    }
    // The reader is selecting text to copy, not asking to jump.
    if (event.detail > 1 || window.getSelection()?.toString()) return;
    const sentence = event.target.closest('[data-sentence-id]');
    if (sentence instanceof HTMLElement) {
      onSentenceSelect(Number(sentence.dataset.sentenceId));
      return;
    }
    const box = event.target.closest('[data-jump-block-index]');
    if (box instanceof HTMLElement) onBlockSelect(Number(box.dataset.jumpBlockIndex));
  };

  /** The focus stays where it is: the sign goes on with the next sentence and would lose it. */
  const handleMouseDown = (event: React.MouseEvent<HTMLElement>) => {
    if (signOf(event)) event.preventDefault();
    if (event.button === 0) onPressBegins(event.detail);
  };

  return (
    <article ref={articleRef} className={isBesidePanel ? `${styles.article} ${styles.besidePanel}` : styles.article} onMouseDown={handleMouseDown} onClick={handleClick}>
      <div data-text-width />
      {sections.map((section, index) => {
        const { first, end } = section;
        const { sentenceId, blockIndex } = index === markedSection ? marked ?? read : read;
        const isActive = blockIndex !== null && blockIndex >= first && blockIndex < end;
        return (
          <TextSection
            key={first}
            documentId={document.id}
            blocks={document.blocks}
            section={section}
            isBuilt={built.has(index)}
            readCount={read.blockIndex === null ? 0 : Math.min(Math.max(0, read.blockIndex - first), end - first)}
            activeBlockIndex={isActive ? blockIndex : null}
            activeSentenceId={isActive ? sentenceId : null}
            isPreparing={isActive && sentenceId === activeSentenceId && isPreparing}
            readAloud={readAloud}
            bookmarkMarks={bookmarkMarks}
            markers={markers}
            pageLabels={pageLabels}
          />
        );
      })}
      {children}
    </article>
  );
};
