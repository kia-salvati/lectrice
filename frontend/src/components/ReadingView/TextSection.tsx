import { memo } from 'react';
import type { Block, DocumentId, ReadAloud } from '../../types/document';
import { captionAfter } from '../../utils/figures';
import type { PageMarkerPlan } from '../../utils/pages';
import type { TextSection as Section } from '../../utils/textSections';
import { BlockView } from './BlockView';
import styles from './ReadingView.module.css';

interface TextSectionProps {
  documentId: DocumentId;
  /** All of the book. */
  blocks: readonly Block[];
  section: Section;
  /** It is on the page. The others stand empty for a moment after a book was opened. */
  isBuilt: boolean;
  /** How many of its blocks have been read. */
  readCount: number;
  /** Null unless it is in this section, so the others are not drawn again as playback moves. */
  activeBlockIndex: number | null;
  activeSentenceId: number | null;
  isPreparing: boolean;
  readAloud: ReadAloud;
  bookmarkMarks: ReadonlyMap<number, string>;
  markers: PageMarkerPlan;
  pageLabels: ReadonlyMap<number, string>;
}

/** Some blocks of the text in a row. `openText.ts` writes the look and the width on it. */
export const TextSection = memo(({ documentId, blocks, section: { first, end }, isBuilt, readCount, activeBlockIndex, activeSentenceId, isPreparing, readAloud, bookmarkMarks, markers, pageLabels }: TextSectionProps) => (
  <div className={styles.section} data-text-section>
    {isBuilt && blocks.slice(first, end).map((block, at) => {
      const blockIndex = first + at;
      const isActive = blockIndex === activeBlockIndex;
      return (
        <BlockView
          key={block.id}
          documentId={documentId}
          block={block}
          blockIndex={blockIndex}
          figureCaption={block.kind === 'figure' ? captionAfter(blocks, blockIndex) : null}
          isActive={isActive}
          activeSentenceId={isActive ? activeSentenceId : null}
          isRead={at < readCount}
          isPreparing={isActive && isPreparing}
          readAloud={readAloud}
          bookmarks={bookmarkMarks.get(blockIndex) ?? ''}
          markers={markers}
          pageLabels={pageLabels}
        />
      );
    })}
  </div>
));
