import controls from '../../styles/controls.module.css';
import styles from './FirstBookCard.module.css';

interface FirstBookCardProps {
  maxUploadMb: number;
  buttonRef: React.RefObject<HTMLButtonElement | null>;
  onOpenPdf: () => void;
}

/** In a library without books: what Lectrice does, and the way to the first one. */
export const FirstBookCard = ({ maxUploadMb, buttonRef, onOpenPdf }: FirstBookCardProps) => (
  <section className={styles.card}>
    <h2 className={styles.title}>Open a PDF to start listening</h2>
    <p className={styles.text}>Lectrice extracts the text, removes running headers, page numbers, citation markers and reference lists, keeps footnotes as small notes, and reads the text aloud with a local voice. Nothing leaves this computer.</p>
    <button ref={buttonRef} type="button" className={`${controls.button} ${controls.primary}`} onClick={onOpenPdf}>Open PDF…</button>
    <p className={styles.muted}>or drop files anywhere in this window · PDFs with a text layer, up to {maxUploadMb} MB</p>
  </section>
);
