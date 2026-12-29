import { useEffect, useId, useRef, useState } from 'react';
import controls from '../../../styles/controls.module.css';
import type { BookRemovalFacts } from '../../commands/types';
import desktop from '../../styles/controls.module.css';
import { removalText } from '../../utils/bookRemoval';
import { ModalDialog } from '../../../components/ModalDialog/ModalDialog';
import styles from './RemoveBookDialog.module.css';

interface RemoveBookDialogProps {
  title: string;
  /** Null until the shell has measured the book; "Remove" waits for it. */
  facts: BookRemovalFacts | null;
  /** It is the book that is read now. */
  stopsVoice: boolean;
  onKeep: () => void;
  onRemove: (deleteExports: boolean) => void;
}

/** "Remove from library": what goes, and whether the book's finished audiobooks go with it. */
export const RemoveBookDialog = ({ title, facts, stopsVoice, onKeep, onRemove }: RemoveBookDialogProps) => {
  const [deleteExports, setDeleteExports] = useState(false);
  const noteId = useId();
  const cancelRef = useRef<HTMLButtonElement>(null);
  // After the dialog has opened itself, so the safe answer has the focus whatever the body holds.
  useEffect(() => cancelRef.current?.focus(), []);
  const text = removalText(facts, stopsVoice);
  return (
    <ModalDialog
      title={`Remove “${title}”?`}
      showClose={false}
      onClose={onKeep}
      footer={(
        <>
          <button ref={cancelRef} type="button" className={controls.button} onClick={onKeep}>Cancel</button>
          <button type="button" className={`${controls.button} ${desktop.dangerButton}`} disabled={facts === null} onClick={() => onRemove(deleteExports)}>Remove</button>
        </>
      )}
    >
      <div className={styles.body}>
        <p>{text.body}</p>
        {text.unfinishedExport && <p>{text.unfinishedExport}</p>}
        {text.voiceStops && <p>{text.voiceStops}</p>}
        {text.keptExports && (
          <label className={styles.choice}>
            <input type="checkbox" checked={deleteExports} aria-describedby={noteId} onChange={(event) => setDeleteExports(event.target.checked)} />
            <span>{text.keptExports.deleteLabel}</span>
            <span id={noteId} className={`${desktop.muted} ${styles.note}`}>{text.keptExports.note}</span>
          </label>
        )}
      </div>
    </ModalDialog>
  );
};
