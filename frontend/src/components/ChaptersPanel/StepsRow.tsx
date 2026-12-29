import type { BookSearch } from '../../hooks/useBookSearch';
import type { FoundSteps } from '../../hooks/useFoundSteps';
import controls from '../../styles/controls.module.css';
import { countText, placeNumberText } from '../../utils/foundText';
import { DownIcon, UpIcon } from '../icons/icons';
import styles from './StepsRow.module.css';

interface StepsRowProps {
  search: BookSearch;
  steps: FoundSteps;
  nextRef?: React.Ref<HTMLButtonElement>;
  /** Behind the arrows. */
  children?: React.ReactNode;
}

const stepText = (total: number, index: number | null): string => {
  if (index !== null) return placeNumberText(index, total);
  return total === 1 ? '1 place' : `${countText(total)} places`;
};

/** Under the field: "2 of 12" and the arrows to the place before and the next one. */
export const StepsRow = ({ search: { results }, steps: { shown, step }, nextRef, children }: StepsRowProps) => {
  const total = results?.total ?? 0;
  return (
    <div className={styles.steps}>
      <span className={styles.count}>{total > 0 && stepText(total, shown?.index ?? null)}</span>
      <button type="button" className={`${controls.iconButton} ${styles.arrow}`} aria-label="The place before" title="The place before (Shift + Enter)" disabled={total === 0} onClick={() => step(-1)}><UpIcon /></button>
      <button ref={nextRef} type="button" className={`${controls.iconButton} ${styles.arrow}`} aria-label="The next place" title="The next place (Enter)" disabled={total === 0} onClick={() => step(1)}><DownIcon /></button>
      {children}
    </div>
  );
};
