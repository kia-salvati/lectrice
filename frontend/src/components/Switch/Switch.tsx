import styles from './Switch.module.css';

interface SwitchProps {
  /** For the label's `htmlFor`. */
  id: string;
  checked: boolean;
  /** The id of a line that explains it. */
  describedBy?: string;
  onChange: (checked: boolean) => void;
}

export const Switch = ({ id, checked, describedBy, onChange }: SwitchProps) => (
  <input type="checkbox" role="switch" id={id} className={styles.switch} checked={checked} aria-describedby={describedBy} onChange={(event) => onChange(event.target.checked)} />
);
