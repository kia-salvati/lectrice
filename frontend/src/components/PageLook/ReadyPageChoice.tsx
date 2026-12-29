import { useId } from 'react';
import { changePageLook } from '../../hooks/pageLook';
import { READY_PAGES, READY_PAGE_NAMES, shapeVariables } from '../../utils/pageLook';
import type { ReadyPage } from '../../utils/pageLook';
import styles from './PageLook.module.css';

const READY_PAGE_LABEL: Record<ReadyPage, string> = { usual: 'Usual', airy: 'Airy', clearLetters: 'Clear letters' };
const SAMPLE = 'Calm words\nin a row';

/** Three mixes that go together, each with a sample of itself. `value`: null when the page is none of them. */
export const ReadyPageChoice = ({ value }: { value: ReadyPage | null }) => {
  const name = useId();
  return (
    <div className={styles.readyPages} role="radiogroup" aria-label="Ready pages">
      {READY_PAGE_NAMES.map((page) => (
        <label key={page} className={styles.readyPage}>
          <input type="radio" name={name} value={page} checked={page === value} onChange={() => changePageLook(READY_PAGES[page])} />
          <span className={styles.sample} style={shapeVariables(READY_PAGES[page]) as React.CSSProperties} aria-hidden="true">{SAMPLE}</span>
          <span>{READY_PAGE_LABEL[page]}</span>
        </label>
      ))}
    </div>
  );
};
