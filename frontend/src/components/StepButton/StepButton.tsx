import controls from '../../styles/controls.module.css';
import styles from './StepButton.module.css';

interface StepButtonProps {
  /** Without it the button is named by what it shows. */
  label?: string;
  isRound?: boolean;
  /** Nothing further in this direction. The button stays reachable, so the keyboard's focus isn't lost on the last step. */
  isAtEnd: boolean;
  onPress: () => void;
  children: React.ReactNode;
}

/** One step down or up beside a value. */
export const StepButton = ({ label, isRound = false, isAtEnd, onPress, children }: StepButtonProps) => (
  <button type="button" className={isRound ? `${controls.iconButton} ${styles.round}` : `${controls.button} ${styles.text}`} aria-label={label} title={label} aria-disabled={isAtEnd} onClick={isAtEnd ? undefined : onPress}>{children}</button>
);
