import controls from '../../styles/controls.module.css';
import styles from './BookList.module.css';

interface BookListProps {
  heading: string;
  hasMore: boolean;
  isLoadingMore: boolean;
  /** Why "Show more" failed, when it did; the list stays and the button tries again. */
  moreErrorText: string | null;
  onShowMore: () => void;
  /** A <BookRow/> for each book. */
  children: React.ReactNode;
}

const HEADING_ID = 'books-heading';

const moreLabel = (isLoading: boolean, failed: boolean): string => {
  if (isLoading) return 'Loading…';
  return failed ? 'Try again' : 'Show more';
};

export const BookList = ({ heading, hasMore, isLoadingMore, moreErrorText, onShowMore, children }: BookListProps) => (
  <section aria-labelledby={HEADING_ID}>
    <h2 id={HEADING_ID} className={styles.heading}>{heading}</h2>
    <ul className={styles.list}>{children}</ul>
    {moreErrorText !== null && <p className={styles.moreError} role="alert">Couldn't load more documents. {moreErrorText}</p>}
    {hasMore && (
      <button type="button" className={`${controls.button} ${styles.more}`} disabled={isLoadingMore} onClick={onShowMore}>{moreLabel(isLoadingMore, moreErrorText !== null)}</button>
    )}
  </section>
);
