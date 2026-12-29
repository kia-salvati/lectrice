import { useId } from 'react';
import styles from './PillChoice.module.css';

interface PillChoiceProps<Value extends string> {
  values: readonly Value[];
  labels: Record<Value, string>;
  value: Value;
  /** The ids of its name, and of a line that explains it. */
  labelledBy: string;
  describedBy?: string;
  onChange: (value: Value) => void;
}

/** One of a few, side by side. */
export const PillChoice = <Value extends string>({ values, labels, value, labelledBy, describedBy, onChange }: PillChoiceProps<Value>) => {
  const name = useId();
  return (
    <div className={styles.choices} role="radiogroup" aria-labelledby={labelledBy} aria-describedby={describedBy}>
      {values.map((candidate) => (
        <label key={candidate} className={styles.choice}>
          <input type="radio" name={name} value={candidate} checked={candidate === value} onChange={() => onChange(candidate)} />
          <span>{labels[candidate]}</span>
        </label>
      ))}
    </div>
  );
};
