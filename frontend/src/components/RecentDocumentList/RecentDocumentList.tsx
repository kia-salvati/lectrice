import controls from '../../styles/controls.module.css';
import type { DocumentId, DocumentSummary } from '../../types/document';
import { documentTitle } from '../../utils/documentTitle';
import { formatPages, formatPercent } from '../../utils/numbers';
import { percentRead } from '../../utils/progress';
import { formatRelativeTime } from '../../utils/time';
import { BookMenu } from '../BookMenu/BookMenu';
import styles from './RecentDocumentList.module.css';

interface RecentDocumentListProps {
  documents: DocumentSummary[];
  /** Passed in so the relative times stay a pure function of their inputs. */
  now: Date;
  hrefFor: (documentId: DocumentId) => string;
  hasMore: boolean;
  isLoadingMore: boolean;
  /** Why "Show more" failed, when it did; the list stays and the button tries again. */
  moreErrorText: string | null;
  onShowMore: () => void;
  onRename: (book: DocumentSummary) => void;
  /** The desktop's "Remove from library…"; without it the menu doesn't have it. */
  onRemove?: (book: DocumentSummary) => void;
}

const HEADING_ID = 'recent-documents-heading';

const moreLabel = (isLoading: boolean, failed: boolean): string => {
  if (isLoading) return 'Loading…';
  return failed ? 'Try again' : 'Show more';
};

export const RecentDocumentList = ({ documents, now, hrefFor, hasMore, isLoadingMore, moreErrorText, onShowMore, onRename, onRemove }: RecentDocumentListProps) => (
  <section aria-labelledby={HEADING_ID}>
    <h2 id={HEADING_ID} className={styles.heading}>Recent documents</h2>
    <ul className={styles.list}>
      {documents.map((summary) => {
        const percent = percentRead(summary.lastSentenceId, summary.sentenceCount);
        const action = percent === null ? 'Start' : `Continue · ${formatPercent(percent)}`;
        const title = documentTitle(summary);
        return (
          <li key={summary.id} className={styles.item}>
            <a className={styles.row} href={hrefFor(summary.id)}>
              <span className={styles.main}>
                <span className={styles.title}>{title}</span>
                <span className={styles.meta}>{formatPages(summary.pageCount)} · opened {formatRelativeTime(summary.lastOpenedAt, now)}</span>
              </span>
              <span className={styles.side}>
                <span className={styles.action}>{action}</span>
                {percent !== null && <span className={styles.track} aria-hidden="true"><span className={styles.fill} style={{ width: `${percent}%` }} /></span>}
              </span>
            </a>
            <BookMenu title={title} onRename={() => onRename(summary)} onRemove={onRemove && (() => onRemove(summary))} />
          </li>
        );
      })}
    </ul>
    {moreErrorText !== null && <p className={styles.moreError} role="alert">Couldn't load more documents. {moreErrorText}</p>}
    {hasMore && (
      <button type="button" className={`${controls.button} ${styles.more}`} disabled={isLoadingMore} onClick={onShowMore}>{moreLabel(isLoadingMore, moreErrorText !== null)}</button>
    )}
  </section>
);
