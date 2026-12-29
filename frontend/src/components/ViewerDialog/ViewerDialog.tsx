import { useEffect, useRef } from 'react';
import { useOpenDialog } from '../../hooks/openDialogs';
import { LiveRegions } from '../Announcer/Announcer';
import { CloseIcon } from '../icons/icons';
import styles from './ViewerDialog.module.css';

interface ViewerDialogProps {
  label: string;
  /** Called after the dialog has closed, so the parent can put focus back where it was. */
  onClose: () => void;
  /** Beside the Close button. */
  heading?: React.ReactNode;
  /** Keys of its own, wherever the focus is in the viewer. */
  onKeyDown?: (event: React.KeyboardEvent) => void;
  /** The picture. Free room around it closes the viewer; room the content brings itself is marked `data-backdrop`. */
  children: React.ReactNode;
  footer?: React.ReactNode;
}

/** Marks the history entry the open viewer adds, so Back closes the viewer instead of leaving the book. */
const VIEWER_HISTORY_STATE = { lectriceViewer: true };

const isViewerEntry = (state: unknown): boolean => typeof state === 'object' && state !== null && 'lectriceViewer' in state;

/** Something from the PDF over the whole window, in a native modal dialog: focus trap, Escape, and the reader's shortcuts stay off while a modal is open. */
export const ViewerDialog = ({ label, onClose, heading, onKeyDown, children, footer }: ViewerDialogProps) => {
  const dialogRef = useRef<HTMLDialogElement>(null);
  useOpenDialog('notice');

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    dialog.showModal();
    if (!isViewerEntry(window.history.state)) window.history.pushState(VIEWER_HISTORY_STATE, '');
    const handleBack = () => {
      dialog.close();
      onClose();
    };
    window.addEventListener('popstate', handleBack);
    return () => {
      window.removeEventListener('popstate', handleBack);
      dialog.close();
    };
  }, [onClose]);

  // Closed here rather than by the browser's default, so the page is no longer inert when the parent moves focus.
  const leave = () => {
    dialogRef.current?.close();
    onClose();
    if (isViewerEntry(window.history.state)) window.history.back();
  };

  const handleClick = (event: React.MouseEvent<HTMLDialogElement>) => {
    if (event.target === event.currentTarget || (event.target instanceof HTMLElement && event.target.dataset.backdrop !== undefined)) leave();
  };

  return (
    <dialog ref={dialogRef} className={styles.viewer} data-covers-text aria-label={label} onCancel={leave} onClick={handleClick} onKeyDown={onKeyDown}>
      <LiveRegions />
      <div className={styles.head}>
        <div className={styles.heading}>{heading}</div>
        <button type="button" className={styles.close} onClick={leave}><CloseIcon />Close</button>
      </div>
      <div className={styles.stage} data-backdrop="">{children}</div>
      {footer}
    </dialog>
  );
};
