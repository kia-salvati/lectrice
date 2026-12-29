import { Fragment, memo, useRef } from 'react';
import type { Block, DocumentId, HeadingLevel, ReadAloud, Sentence as SentenceModel } from '../../types/document';
import { isSkippedBlock } from '../../utils/blocks';
import { parseMarks, signsOf } from '../../utils/bookmarkText';
import { hasOwnMarker } from '../../utils/listItems';
import { printedLabel } from '../../utils/pages';
import type { PageMarkerPlan } from '../../utils/pages';
import { BookmarkSign } from '../BookmarkSign/BookmarkSign';
import { FigureView } from '../FigureView/FigureView';
import { PageMarker } from '../PageMarker/PageMarker';
import { Sentence } from '../Sentence/Sentence';
import type { SentenceState } from '../Sentence/Sentence';
import { SkippedBlockView } from '../SkippedBlockView/SkippedBlockView';
import type { SkippedBlockState } from '../SkippedBlockView/SkippedBlockView';
import styles from './ReadingView.module.css';
import { usePlacedSigns } from './usePlacedSigns';

interface BlockViewProps {
  documentId: DocumentId;
  block: Block;
  blockIndex: number;
  /** For a figure: the text of the caption right after it, or null. */
  figureCaption: string | null;
  isActive: boolean;
  /** Only set on the active block; null for every other one, so they never re-render as playback moves. */
  activeSentenceId: number | null;
  isRead: boolean;
  isPreparing: boolean;
  readAloud: ReadAloud;
  /** Its bookmarked sentences and their notes, as `marksByBlock` writes them. */
  bookmarks: string;
  markers: PageMarkerPlan;
  pageLabels: ReadonlyMap<number, string>;
}

const HEADING_TAG: Record<HeadingLevel, 'h1' | 'h2' | 'h3' | 'h4' | 'h5' | 'h6'> = { 1: 'h1', 2: 'h2', 3: 'h3', 4: 'h4', 5: 'h5', 6: 'h6' };
const HEADING_CLASS: Record<HeadingLevel, string> = { 1: styles.heading1, 2: styles.heading2, 3: styles.headingSmall, 4: styles.headingSmall, 5: styles.headingSmall, 6: styles.headingSmall };
const PARAGRAPH_CLASS: Record<'paragraph' | 'listItem' | 'note' | 'footnote', string> = { paragraph: styles.paragraph, listItem: styles.listItem, note: styles.note, footnote: styles.footnote };

const sentenceState = (sentence: SentenceModel, activeSentenceId: number | null, isRead: boolean, isPreparing: boolean): SentenceState => {
  if (sentence.id === activeSentenceId) return isPreparing ? 'activePreparing' : 'active';
  // Ids are sequential, so earlier sentences of the active block are read too.
  if (isRead || (activeSentenceId !== null && sentence.id < activeSentenceId)) return 'read';
  return 'unread';
};

const blockState = (isActive: boolean, isRead: boolean, isPreparing: boolean): SkippedBlockState => {
  if (isActive) return isPreparing ? 'activePreparing' : 'active';
  return isRead ? 'read' : 'unread';
};

export const BlockView = memo(({ documentId, block, blockIndex, figureCaption, isActive, activeSentenceId, isRead, isPreparing, readAloud, bookmarks, markers, pageLabels }: BlockViewProps) => {
  const markerFor = (pageIndex: number) => <PageMarker label={printedLabel(pageLabels, pageIndex)} pageIndex={pageIndex} />;

  const saved = parseMarks(bookmarks);
  const blockRef = useRef<HTMLDivElement>(null);
  const hasSigns = saved.size > 0 || isActive;
  usePlacedSigns(blockRef, hasSigns);
  const blockClass = hasSigns ? `${styles.block} ${styles.withSigns}` : styles.block;
  const blockProps = { ref: blockRef, className: blockClass, 'data-block-index': blockIndex, 'data-read-now': isActive || undefined };
  // After the text and not in it: an element between two words changes how far apart they stand.
  const signs = signsOf(block, saved, activeSentenceId).map((sign) => <BookmarkSign key={sign.sentenceId} {...sign} />);

  if (block.kind === 'figure') {
    return (
      <div className={`${styles.block} ${styles.figureBlock}`} data-block-index={blockIndex}>
        <FigureView documentId={documentId} image={block.image} caption={figureCaption} pageIndex={block.pageIndex} pageLabel={printedLabel(pageLabels, block.pageIndex)} marker={markers.beforeBlock.has(block.id) ? markerFor(block.pageIndex) : null} />
      </div>
    );
  }

  if (isSkippedBlock(block)) {
    const firstSentence = block.sentences[0];
    const hasMarker = block.kind === 'caption' ? firstSentence !== undefined && markers.beforeSentence.has(firstSentence.id) : markers.beforeBlock.has(block.id);
    return (
      <div {...blockProps} className={block.kind === 'caption' ? `${blockClass} ${styles.captionBlock}` : blockClass}>
        <SkippedBlockView block={block} blockIndex={blockIndex} state={blockState(isActive, isRead, isPreparing)} activeSentenceId={activeSentenceId} isPreparing={isPreparing} readSkipped={readAloud.skippedBlocks} marker={hasMarker ? markerFor(block.pageIndex) : null} />
        {signs}
      </div>
    );
  }

  const sentences = block.sentences.map((sentence, index) => (
    <Fragment key={sentence.id}>
      {index > 0 && ' '}
      {markers.beforeSentence.has(sentence.id) && <span className={styles.margin}>{markerFor(sentence.pageIndex)}</span>}
      <Sentence sentence={sentence} state={sentenceState(sentence, activeSentenceId, isRead, isPreparing)} />
    </Fragment>
  ));

  if (block.kind === 'heading') {
    const Heading = HEADING_TAG[block.level];
    return <div {...blockProps}><Heading className={HEADING_CLASS[block.level]}>{sentences}</Heading>{signs}</div>;
  }
  const firstSentence = block.sentences[0];
  const isNumbered = block.kind === 'listItem' && firstSentence !== undefined && hasOwnMarker(firstSentence.text);
  return <div {...blockProps}><p className={isNumbered ? styles.numberedItem : PARAGRAPH_CLASS[block.kind]} role={block.kind === 'footnote' ? 'note' : undefined}>{sentences}</p>{signs}</div>;
});
