import { UndoIcon } from '../icons/icons';
import { heldHandlers } from '../PillOffers/heldHandlers';
import styles from './BackButton.module.css';

interface BackButtonProps {
  /** "p. 37" */
  pageText: string;
  onBack: () => void;
  onHeldChange: (held: boolean) => void;
}

/** F1-A: the way back after a jump. */
export const BackButton = ({ pageText, onBack, onHeldChange }: BackButtonProps) => (
  <button type="button" className={styles.back} onClick={onBack} {...heldHandlers(onHeldChange)}><UndoIcon />Back to {pageText}</button>
);
