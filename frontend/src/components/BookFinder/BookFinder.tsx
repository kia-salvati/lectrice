import { MAX_QUERY_LENGTH } from '../../hooks/useBookSearch';
import field from '../ChaptersPanel/SearchField.module.css';
import { CloseIcon, FindIcon } from '../icons/icons';
import styles from './BookFinder.module.css';

interface BookFinderProps {
  query: string;
  onQueryChange: (query: string) => void;
  fieldRef: React.RefObject<HTMLInputElement | null>;
}

/** "Find a book" above the list. Escape empties it. */
export const BookFinder = ({ query, onQueryChange, fieldRef }: BookFinderProps) => (
  <div className={`${field.field} ${styles.finder}`}>
    <FindIcon />
    <input
      ref={fieldRef}
      type="text"
      className={field.input}
      placeholder="Find a book"
      aria-label="Find a book"
      maxLength={MAX_QUERY_LENGTH}
      autoComplete="off"
      spellCheck={false}
      value={query}
      onChange={(event) => onQueryChange(event.target.value)}
      onKeyDown={(event) => {
        // Escape is also "Cancel" for a PDF that is being read.
        if (event.key !== 'Escape' || query === '') return;
        onQueryChange('');
        event.preventDefault();
        event.stopPropagation();
      }}
    />
    {query && (
      <button
        type="button"
        className={field.clear}
        aria-label="Clear"
        onClick={() => {
          onQueryChange('');
          fieldRef.current?.focus();
        }}
      ><CloseIcon /></button>
    )}
  </div>
);
