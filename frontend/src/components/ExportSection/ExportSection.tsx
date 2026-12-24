import { useId } from 'react';
import controls from '../../styles/controls.module.css';
import styles from './ExportSection.module.css';

interface ExportSectionProps {
  isOpen: boolean;
  onOpenChange: (open: boolean) => void;
  /** So the reader can scroll it into view. */
  ref: React.Ref<HTMLElement>;
  /** The web app's or the shell's export panel. */
  children: React.ReactNode;
}

/** "Export audiobook" as one line of the ⋯ panel; the rest opens under it. */
export const ExportSection = ({ isOpen, onOpenChange, ref, children }: ExportSectionProps) => {
  const id = useId();
  const titleId = `${id}-title`;
  return (
    <section ref={ref} className={styles.section} aria-labelledby={titleId}>
      <div className={styles.head}>
        <h2 id={titleId} className={isOpen ? `${styles.title} ${styles.open}` : styles.title}>Export audiobook</h2>
        <button type="button" className={controls.button} aria-expanded={isOpen} aria-controls={isOpen ? id : undefined} aria-describedby={titleId} onClick={() => onOpenChange(!isOpen)}>{isOpen ? 'Hide' : 'Export…'}</button>
      </div>
      {isOpen && <div id={id} className={styles.body}>{children}</div>}
    </section>
  );
};
