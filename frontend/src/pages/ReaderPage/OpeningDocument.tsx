import { PlayerRoom } from '../../components/PlayerRoom/PlayerRoom';
import { useEscapeKey } from '../../hooks/useEscapeKey';
import centered from '../../styles/centered.module.css';
import controls from '../../styles/controls.module.css';
import styles from './ReaderPage.module.css';

interface OpeningDocumentProps {
  isUpdating: boolean;
  /** Leaves the update: the book stays as it was. */
  onCancel: () => void;
}

/** One status region for both cases, so a screen reader hears the switch to "updating" once. The button is outside it. */
export const OpeningDocument = ({ isUpdating, onCancel }: OpeningDocumentProps) => {
  useEscapeKey(onCancel, isUpdating);
  return (
    <PlayerRoom className={centered.centered}>
      <div className={styles.opening} role="status">
        {isUpdating ? (
          <>
            <h1 className={centered.title}>Updating this book…</h1>
            <p className={`${centered.text} ${styles.updatingText}`}>This version of Lectrice cleans PDFs better, so it goes through the book once more. It can take up to a minute. Your reading place is kept.</p>
            <progress className={styles.updatingProgress} aria-label="Updating this book" />
          </>
        ) : <p className={centered.text}>Opening document…</p>}
      </div>
      {isUpdating && <div className={centered.actions}><button type="button" className={controls.button} onClick={onCancel}>Cancel</button></div>}
    </PlayerRoom>
  );
};
