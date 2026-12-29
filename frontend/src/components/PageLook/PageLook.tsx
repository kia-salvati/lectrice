import { useEffect, useId, useState, useSyncExternalStore } from 'react';
import { lettersInPage, prepareLetters } from '../../hooks/appearance';
import { changePageLook, usePageLook } from '../../hooks/pageLook';
import { LETTERS, LINES, SPACINGS, WIDTHS, readyPageOf } from '../../utils/pageLook';
import type { Letters, Lines, Spacing, Width } from '../../utils/pageLook';
import { DownIcon, UpIcon } from '../icons/icons';
import { PillChoice } from '../PillChoice/PillChoice';
import { Switch } from '../Switch/Switch';
import { TextSizePicker } from '../TextSizePicker/TextSizePicker';
import styles from './PageLook.module.css';
import { PaperChoice } from './PaperChoice';
import { ReadyPageChoice } from './ReadyPageChoice';

const LETTERS_LABEL: Record<Letters, string> = { usual: 'Usual', clear: 'Clear', dyslexic: 'Dyslexic' };
const STEP_LABEL: Record<Lines | Spacing, string> = { usual: 'Usual', wide: 'Wide', wider: 'Wider' };
const WIDTH_LABEL: Record<Width, string> = { usual: 'Usual', narrow: 'Narrow', wide: 'Wide' };
/** From the narrowest on. */
const WIDTHS_IN_ORDER: readonly Width[] = ['narrow', ...WIDTHS.filter((width) => width !== 'narrow')];

interface SingleChoiceProps<Value extends string> { name: string; values: readonly Value[]; labels: Record<Value, string>; value: Value; onChange: (value: Value) => void; }

const SingleChoice = <Value extends string>({ name, ...choice }: SingleChoiceProps<Value>) => {
  const nameId = useId();
  return <div className={styles.single}><span id={nameId}>{name}</span><PillChoice labelledBy={nameId} {...choice} /></div>;
};

interface PageLookProps {
  /** A line under "Text size". */
  sizeNote?: string;
}

/** 4.1-A: how the page of a book looks. The same in the panel beside the text and in the settings; every press shows at once in the book. */
export const PageLook = ({ sizeNote }: PageLookProps) => {
  const look = usePageLook();
  const readyPage = readyPageOf(look);
  // Whoever changed a single thing finds it again.
  const [showsSingles, setShowsSingles] = useState(readyPage === null);
  const singlesId = useId();
  const quietId = useId();
  const quietNoteId = useId();
  const areLettersInPage = useSyncExternalStore(lettersInPage.subscribe, lettersInPage.get);
  useEffect(() => {
    void prepareLetters();
  }, []);
  return (
    <div className={styles.look}>
      <ReadyPageChoice value={readyPage} />
      <div className={styles.line}>
        <div>
          <div className={styles.name}>Text size</div>
          {sizeNote && <div className={styles.note}>{sizeNote}</div>}
        </div>
        <TextSizePicker />
      </div>
      <PaperChoice value={look.paper} />
      <div className={styles.part}>
        <div className={styles.line}>
          <button type="button" className={styles.disclosure} aria-expanded={showsSingles} aria-controls={singlesId} onClick={() => setShowsSingles(!showsSingles)}>
            {showsSingles ? <UpIcon /> : <DownIcon />}Change one thing
          </button>
          {look.letters !== 'usual' && !areLettersInPage && <span className={`${styles.note} ${styles.coming}`}>Letters on their way…</span>}
        </div>
        <div id={singlesId} className={styles.singles} hidden={!showsSingles}>
          <SingleChoice name="Letters" values={LETTERS} labels={LETTERS_LABEL} value={look.letters} onChange={(letters) => changePageLook({ letters })} />
          <SingleChoice name="Lines" values={LINES} labels={STEP_LABEL} value={look.lines} onChange={(lines) => changePageLook({ lines })} />
          <SingleChoice name="Spacing" values={SPACINGS} labels={STEP_LABEL} value={look.spacing} onChange={(spacing) => changePageLook({ spacing })} />
          <SingleChoice name="Width" values={WIDTHS_IN_ORDER} labels={WIDTH_LABEL} value={look.width} onChange={(width) => changePageLook({ width })} />
        </div>
      </div>
      <div className={`${styles.line} ${styles.part}`}>
        <div>
          <label htmlFor={quietId} className={styles.name}>Quiet the other paragraphs</label>
          <div id={quietNoteId} className={styles.note}>In the book you listen to</div>
        </div>
        <Switch id={quietId} checked={look.quiet} describedBy={quietNoteId} onChange={(quiet) => changePageLook({ quiet })} />
      </div>
    </div>
  );
};
