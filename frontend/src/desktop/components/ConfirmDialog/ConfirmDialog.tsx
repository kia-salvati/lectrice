import { ModalDialog } from '../../../components/ModalDialog/ModalDialog';
import controls from '../../../styles/controls.module.css';
import desktop from '../../styles/controls.module.css';

interface ConfirmDialogProps {
  title: string;
  text: string;
  cancelLabel: string;
  confirmLabel: string;
  /** The confirm button in the error look (Delete, Cancel export). */
  danger?: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}

/** A question with two buttons; the safe one comes first and the primary one last. */
export const ConfirmDialog = ({ title, text, cancelLabel, confirmLabel, danger = false, onCancel, onConfirm }: ConfirmDialogProps) => (
  <ModalDialog
    title={title}
    showClose={false}
    onClose={onCancel}
    footer={(
      <>
        <button type="button" className={controls.button} onClick={onCancel}>{cancelLabel}</button>
        <button type="button" className={`${controls.button} ${danger ? desktop.dangerButton : controls.primary}`} onClick={onConfirm}>{confirmLabel}</button>
      </>
    )}
  >
    <p>{text}</p>
  </ModalDialog>
);
