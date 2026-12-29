import { memo, useEffect, useMemo } from 'react';
import type { BookSearch } from '../../hooks/useBookSearch';
import type { FoundSteps } from '../../hooks/useFoundSteps';
import controls from '../../styles/controls.module.css';
import type { FoundPlace } from '../../types/api';
import type { TocEntry } from '../../types/document';
import { findSpans } from '../../utils/fold';
import { countText } from '../../utils/foundText';
import { formatCount } from '../../utils/numbers';
import { formatPageMarker } from '../../utils/pages';
import { useAnnounce } from '../Announcer/useAnnounce';
import panel from './ChaptersPanel.module.css';
import styles from './FoundList.module.css';

interface FoundListProps {
  search: BookSearch;
  steps: FoundSteps;
  toc: readonly TocEntry[];
  pageLabelOf: (pageIndex: number) => string;
  /** A chapter or a bookmark with a note. A place in the text is only shown (`steps`). */
  onSelect: (sentenceId: number) => void;
}

const NO_NOTES: readonly FoundPlace[] = [];

interface FoundRowProps {
  before: string;
  match: string;
  after: string;
  pageLabel: string;
  /** The page shows this place. */
  isHere?: boolean;
  /** Given back to `onSelect`, which stays the same function, so a step draws two rows of a thousand. */
  id: number;
  onSelect: (id: number) => void;
}

const FoundRow = memo(({ before, match, after, pageLabel, isHere = false, id, onSelect }: FoundRowProps) => (
  <li className={isHere ? `${styles.row} ${styles.here}` : styles.row} data-panel-line data-found-here={isHere || undefined}>
    <button type="button" className={styles.text} data-panel-row aria-current={isHere ? 'true' : undefined} onClick={() => onSelect(id)}>{before}<b>{match}</b>{after}<span className={panel.srOnly}>, page {pageLabel}</span></button>
    <span className={styles.page} aria-hidden="true">{formatPageMarker(pageLabel)}</span>
  </li>
));

/** What the field finds: chapters by their title, bookmarks by their note, then places in the text, each in the order of the book. */
export const FoundList = ({ search, steps: { shown, choose }, toc, pageLabelOf, onSelect }: FoundListProps) => {
  const { foldedQuery, results, isSearching, error, query } = search;
  const announce = useAnnounce();
  const chapters = useMemo(() => toc.flatMap((entry) => {
    const [span] = findSpans(entry.title, foldedQuery, 1);
    return span ? [{ entry, before: entry.title.slice(0, span.start), match: entry.title.slice(span.start, span.end), after: entry.title.slice(span.end) }] : [];
  }), [toc, foldedQuery]);

  const total = results?.total ?? null;
  const notes = results?.notes ?? NO_NOTES;
  const isNothingFound = total === 0 && notes.length === 0 && chapters.length === 0;
  useEffect(() => {
    if (total !== null && !isSearching) announce(isNothingFound ? 'Nothing found' : `${chapters.length} chapters, ${notes.length} notes, ${countText(total)} places in the text`);
  }, [announce, total, isSearching, isNothingFound, chapters.length, notes.length]);

  return (
    <>
      {chapters.length > 0 && (
        <>
          <h3 className={panel.group}>Chapters · {formatCount(chapters.length)}</h3>
          <ul className={panel.list}>
            {chapters.map(({ entry, ...parts }) => <FoundRow key={entry.id} {...parts} pageLabel={pageLabelOf(entry.pageIndex)} id={entry.sentenceId} onSelect={onSelect} />)}
          </ul>
        </>
      )}
      {error !== null && <p className={panel.noMatch} role="alert">The search didn't work. <button type="button" className={controls.button} onClick={search.retry}>Try again</button></p>}
      {notes.length > 0 && (
        <>
          <h3 className={panel.group}>In your notes · {formatCount(notes.length)}</h3>
          <ul className={isSearching ? `${panel.list} ${styles.old}` : panel.list}>
            {notes.map((place) => <FoundRow key={place.sentenceId} before={place.before} match={place.match} after={place.after} pageLabel={pageLabelOf(place.pageIndex)} id={place.sentenceId} onSelect={onSelect} />)}
          </ul>
        </>
      )}
      {results !== null && results.total > 0 && (
        <>
          <h3 className={panel.group}>In the text · {countText(results.total)}</h3>
          {results.first > 0 && <button type="button" className={`${controls.button} ${styles.more}`} disabled={search.isLoadingMore} onClick={search.loadEarlier}>{search.isLoadingMore ? 'Loading…' : 'Show earlier ones'}</button>}
          <ul className={isSearching ? `${panel.list} ${styles.old}` : panel.list}>
            {results.items.map((place, at) => {
              const index = results.first + at;
              return <FoundRow key={index} before={place.before} match={place.match} after={place.after} pageLabel={pageLabelOf(place.pageIndex)} isHere={index === shown?.index} id={index} onSelect={choose} />;
            })}
          </ul>
          {results.first + results.items.length < results.total && <button type="button" className={`${controls.button} ${styles.more}`} disabled={search.isLoadingMore} onClick={search.loadMore}>{search.isLoadingMore ? 'Loading…' : 'Show more'}</button>}
        </>
      )}
      {isNothingFound && !isSearching && <p className={panel.noMatch}>Nothing found for “{query.trim()}”.</p>}
      {results === null && error === null && chapters.length === 0 && <p className={panel.noMatch}>Searching…</p>}
    </>
  );
};
