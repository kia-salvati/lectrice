import { useId } from 'react';
import type { ReadAloud } from '../../types/document';
import styles from './ReadAloudSwitches.module.css';

interface ReadAloudSwitchesProps { value: ReadAloud; onChange: (next: ReadAloud) => void; }

/** One line: "Read aloud", then what is read besides the text. */
export const ReadAloudSwitches = ({ value, onChange }: ReadAloudSwitchesProps) => {
  const titleId = useId();
  return (
    <div className={styles.line} role="group" aria-labelledby={titleId}>
      <span id={titleId}>Read aloud</span>
      <label>
        <input type="checkbox" role="switch" checked={value.skippedBlocks} onChange={(event) => onChange({ ...value, skippedBlocks: event.target.checked })} />
        <span>Code &amp; tables</span>
      </label>
      <label>
        <input type="checkbox" role="switch" checked={value.footnotes} onChange={(event) => onChange({ ...value, footnotes: event.target.checked })} />
        <span>Footnotes</span>
      </label>
    </div>
  );
};
