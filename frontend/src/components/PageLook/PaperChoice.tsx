import { useId } from 'react';
import { DARK_QUERY } from '../../config/constants';
import { changePageLook } from '../../hooks/pageLook';
import { useMediaQuery } from '../../hooks/useMediaQuery';
import { PAPERS, shownPaper, shownThemeOf } from '../../utils/pageLook';
import type { Paper } from '../../utils/pageLook';
import styles from './PageLook.module.css';

const PAPER_LABEL: Record<Paper, string> = { system: 'System', light: 'Light', cream: 'Cream', dark: 'Dark', black: 'Black', strong: 'Strong contrast', strongDark: 'Strong contrast, dark' };

/** The papers as round samples in their own colours; the name of the chosen one stands beside "Paper". */
export const PaperChoice = ({ value }: { value: Paper }) => {
  const systemIsDark = useMediaQuery(DARK_QUERY);
  const name = useId();
  const nameId = useId();
  return (
    <div className={styles.papers}>
      <div className={styles.line}><span id={nameId} className={styles.name}>Paper</span><span className={styles.chosen} aria-hidden="true">{PAPER_LABEL[value]}</span></div>
      <div className={styles.swatches} role="radiogroup" aria-labelledby={nameId}>
        {PAPERS.map((paper) => {
          const shown = shownPaper(paper, systemIsDark);
          return (
            <label key={paper} className={styles.swatch} title={PAPER_LABEL[paper]}>
              <input type="radio" name={name} value={paper} aria-label={PAPER_LABEL[paper]} checked={paper === value} onChange={() => changePageLook({ paper })} />
              <span className={styles.paper} data-theme={shownThemeOf(shown)} data-paper={shown} aria-hidden="true">{paper === 'system' ? 'Sys' : 'A'}</span>
            </label>
          );
        })}
      </div>
    </div>
  );
};
