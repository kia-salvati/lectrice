import { MAX_QUERY_LENGTH } from '../../hooks/useBookSearch';
import type { BookSearch } from '../../hooks/useBookSearch';
import { CloseIcon, FindIcon } from '../icons/icons';
import { panelRows } from './panelRows';
import styles from './SearchField.module.css';

interface SearchFieldProps {
  search: BookSearch;
  fieldRef: React.RefObject<HTMLInputElement | null>;
  /** The list under the field, for ↓. */
  listRef: React.RefObject<HTMLElement | null>;
  /** Escape in the empty field. */
  onLeave: () => void;
}

/** F5-A: one field for the book's words and its chapters. */
export const SearchField = ({ search, fieldRef, listRef, onLeave }: SearchFieldProps) => {
  const handleKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === 'Escape') {
      if (search.query) search.setQuery('');
      else onLeave();
    } else if (event.key === 'ArrowDown') {
      if (listRef.current) panelRows(listRef.current)[0]?.focus();
    } else {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  };
  return (
    <div className={styles.field}>
      <FindIcon />
      <input ref={fieldRef} type="text" className={styles.input} placeholder="Find a word or a chapter" aria-label="Find a word or a chapter" maxLength={MAX_QUERY_LENGTH} autoComplete="off" spellCheck={false} value={search.query} onChange={(event) => search.setQuery(event.target.value)} onKeyDown={handleKeyDown} />
      {search.query && (
        <button
          type="button"
          className={styles.clear}
          aria-label="Clear"
          onClick={() => {
            search.setQuery('');
            fieldRef.current?.focus();
          }}
        ><CloseIcon /></button>
      )}
    </div>
  );
};
