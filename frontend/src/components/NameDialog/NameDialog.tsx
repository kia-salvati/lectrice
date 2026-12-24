import { useEffect, useId, useRef, useState } from 'react';
import controls from '../../styles/controls.module.css';
import { ModalDialog } from '../ModalDialog/ModalDialog';
import styles from './NameDialog.module.css';

interface NameDialogProps {
  title: string;
  /** On the primary button. */
  action: string;
  initialName: string;
  placeholder?: string;
  maxLength: number;
  isSaving?: boolean;
  /** Why the last try didn't work. */
  problem?: string | null;
  onSave: (typed: string) => void;
  onClose: () => void;
  /** Under the field: another way to a name. */
  children?: React.ReactNode;
}

/** Asks for one name. */
export const NameDialog = ({ title, action, initialName, placeholder, maxLength, isSaving = false, problem = null, onSave, onClose, children }: NameDialogProps) => {
  const [name, setName] = useState(initialName);
  const inputRef = useRef<HTMLInputElement>(null);
  const formId = useId();
  const problemId = useId();
  // After the dialog has opened itself. Selected, so typing replaces the name.
  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, []);
  const isRefused = name.trim() === '';

  return (
    <ModalDialog
      title={title}
      showClose={false}
      onClose={onClose}
      footer={(
        <>
          <button type="button" className={controls.button} onClick={onClose}>Cancel</button>
          <button type="submit" form={formId} className={`${controls.button} ${controls.primary}`} disabled={isRefused || isSaving}>{action}</button>
        </>
      )}
    >
      <form
        id={formId}
        className={styles.form}
        onSubmit={(event) => {
          event.preventDefault();
          if (!isRefused) onSave(name);
        }}
      >
        <input ref={inputRef} type="text" className={styles.name} aria-label="Name" placeholder={placeholder} aria-invalid={problem !== null} aria-describedby={problem === null ? undefined : problemId} maxLength={maxLength} autoComplete="off" value={name} onChange={(event) => setName(event.target.value)} />
        {problem !== null && <p id={problemId} className={styles.problem} role="alert">{problem}</p>}
        {children}
      </form>
    </ModalDialog>
  );
};
