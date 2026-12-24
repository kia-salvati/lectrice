import styles from './StripButton.module.css';

interface StripButtonProps {
  icon: React.ReactNode;
  /** For a screen reader. */
  label: string;
  title?: string;
  onPress: () => void;
  /** The word beside the icon. */
  children?: React.ReactNode;
}

export const StripButton = ({ icon, label, title, onPress, children }: StripButtonProps) => (
  <button type="button" className={children ? styles.button : `${styles.button} ${styles.sign}`} aria-label={label} title={title} onClick={onPress}>{icon}{children}</button>
);

/** Between "Library" and "Chapters". */
export const StripSeparator = () => <span className={styles.separator} aria-hidden="true" />;
