import styles from './StripButton.module.css';

interface StripButtonProps {
  icon: React.ReactNode;
  /** For a screen reader. */
  label: string;
  title?: string;
  onPress: () => void;
  /** The panel that it opens and closes. */
  panel?: { id: string; isOpen: boolean };
  /** That panel is the chapters sheet, which leaves a press on this button to it. */
  opensChapters?: boolean;
  ref?: React.Ref<HTMLButtonElement>;
  /** The word beside the icon. */
  children?: React.ReactNode;
}

export const StripButton = ({ icon, label, title, onPress, panel, opensChapters, ref, children }: StripButtonProps) => (
  <button type="button" ref={ref} className={children ? styles.button : `${styles.button} ${styles.sign}`} aria-label={label} title={title} aria-expanded={panel?.isOpen} aria-controls={panel?.id} data-chapters-trigger={opensChapters} onClick={onPress}>{icon}{children}</button>
);

/** Between "Library" and "Chapters". */
export const StripSeparator = () => <span className={styles.separator} aria-hidden="true" />;
