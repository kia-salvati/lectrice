import { useMemo, useRef } from 'react';
import type { CleanDocument, ReadAloud } from '../../types/document';
import { captionAfter } from '../../utils/figures';
import type { PageMarkerPlan } from '../../utils/pages';
import { BlockView } from './BlockView';
import styles from './ReadingView.module.css';
import { useFoundMarks } from './useFoundMarks';

interface ReadingViewProps {
  document: CleanDocument;
  activeSentenceId: number | null;
  activeBlockIndex: number | null;
  isPreparing: boolean;
  readAloud: ReadAloud;
  /** Block index → its bookmarked sentences (`marksByBlock`). */
  bookmarkMarks: ReadonlyMap<number, string>;
  /** The words to underline, as the search compares them; empty for none. */
  foundQuery: string;
  markers: PageMarkerPlan;
  pageLabels: ReadonlyMap<number, string>;
  /** Any sentence id; playback resolves it onto the current order. */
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

/** The article. One delegated click handler instead of one per sentence. */
export const ReadingView = ({ document, activeSentenceId, activeBlockIndex, isPreparing, readAloud, bookmarkMarks, foundQuery, markers, pageLabels, onSentenceSelect, onPageSelect, onSignPress, onBlockSelect, children }: ReadingViewProps) => {
  const articleRef = useRef<HTMLElement>(null);
  useFoundMarks(articleRef, foundQuery);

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
    if (window.getSelection()?.toString()) return;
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
  };

  // Most of what changes in the reader (a letter in the search field, an open panel) leaves the text alone, and only comparing the blocks of a long book takes a while.
  const blocks = useMemo(() => document.blocks.map((block, blockIndex) => {
    const isActive = blockIndex === activeBlockIndex;
    return (
      <BlockView
        key={block.id}
        documentId={document.id}
        block={block}
        blockIndex={blockIndex}
        figureCaption={block.kind === 'figure' ? captionAfter(document.blocks, blockIndex) : null}
        isActive={isActive}
        activeSentenceId={isActive ? activeSentenceId : null}
        isRead={activeBlockIndex !== null && blockIndex < activeBlockIndex}
        isPreparing={isActive && isPreparing}
        readAloud={readAloud}
        bookmarks={bookmarkMarks.get(blockIndex) ?? ''}
        markers={markers}
        pageLabels={pageLabels}
      />
    );
  }), [document, activeSentenceId, activeBlockIndex, isPreparing, readAloud, bookmarkMarks, markers, pageLabels]);

  return <article ref={articleRef} className={styles.article} onMouseDown={handleMouseDown} onClick={handleClick}>{blocks}{children}</article>;
};
