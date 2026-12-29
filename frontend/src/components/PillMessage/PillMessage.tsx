import { heldHandlers } from '../PillOffers/heldHandlers';
import styles from './PillMessage.module.css';

interface PillMessageProps {
  icon: React.ReactNode;
  /** The whole message, for a screen reader that comes to it. When it appears the announcer says it. */
  label: string;
  /** The message on the screen, where it isn't the label. */
  children?: React.ReactNode;
  /** `<PillAction/>`s. Without any it only tells. */
  actions?: React.ReactNode;
  onHeldChange: (held: boolean) => void;
}

/** What was just done or what happened, for a few seconds above the pill. */
export const PillMessage = ({ icon, label, children = label, actions, onHeldChange }: PillMessageProps) => (
  <div className={actions ? styles.message : `${styles.message} ${styles.plain}`} role="group" aria-label={label} {...heldHandlers(onHeldChange)}>
    {icon}
    <span className={styles.text}>{children}</span>
    {actions}
  </div>
);

export const PillAction = ({ onPress, children }: { onPress: () => void; children: string }) => <button type="button" className={styles.action} onClick={onPress}>{children}</button>;
