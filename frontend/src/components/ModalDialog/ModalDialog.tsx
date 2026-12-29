import { useId, useLayoutEffect, useRef } from 'react';
import { useOpenDialog } from '../../hooks/openDialogs';
import { roomOfPlayerInDialog, useReservedRoom } from '../../hooks/reservedRoom';
import controls from '../../styles/controls.module.css';
import { CloseIcon } from '../icons/icons';
import { LiveRegions } from '../Announcer/Announcer';
import { ScrollBox } from '../ScrollBox/ScrollBox';
import styles from './ModalDialog.module.css';

interface ModalDialogProps {
  title: string;
  /** Hides the ✕; the footer's buttons are then the only way out besides Escape. */
  showClose?: boolean;
  /** `tabbed` is as wide and always as high as it may be: it stands still while its pages change. */
  size?: 'small' | 'wide' | 'tabbed';
  /** The body is one short message: a screen reader reads it with the title. */
  isMessage?: boolean;
  /** False: Escape does nothing for now. */
  canClose?: boolean;
  /** Space plays and pauses while it is open. Not for a question. */
  letsPlay?: boolean;
  /** It belongs to the app and not to a page: a book may be opened under it. */
  isNotice?: boolean;
  /** The small player: a modal makes everything outside dead, so it is drawn inside. The dialog stands above it. */
  player?: React.ReactNode;
  /** Escape, ✕ or a footer button: the parent unmounts the dialog. */
  onClose: () => void;
  children: React.ReactNode;
  footer?: React.ReactNode;
}

const SIZE_CLASS = {
  small: styles.dialog,
  wide: `${styles.dialog} ${styles.wide}`,
  tabbed: `${styles.dialog} ${styles.wide} ${styles.tabbed}`,
};

/** A native modal (`showModal()`: focus trap, Escape, backdrop) in the app's look; buttons right-aligned, primary last. */
export const ModalDialog = ({ title, showClose = true, size = 'small', isMessage = false, canClose = true, letsPlay = false, isNotice = false, player, onClose, children, footer }: ModalDialogProps) => {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const bodyId = useId();
  const playerRoom = useReservedRoom(roomOfPlayerInDialog);
  useOpenDialog(letsPlay ? null : isNotice ? 'notice' : 'question');
  const isAbovePlayer = player !== undefined && playerRoom > 0;

  useLayoutEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    dialog.showModal();
    return () => dialog.close();
  }, []);

  // Escape fires `cancel`; letting the dialog close itself would leave React believing it is open.
  const handleCancel = (event: React.SyntheticEvent) => {
    // React passes the event of a dialog opened inside this one on to this one.
    if (event.target !== event.currentTarget) return;
    event.preventDefault();
    if (canClose) onClose();
  };

  // A second Escape closes a dialog without asking `cancel`; stopped at the key, it never gets that far.
  const holdOpen = (event: React.KeyboardEvent) => {
    if (event.key === 'Escape') event.preventDefault();
  };

  return (
    <dialog ref={dialogRef} data-player-keys={letsPlay || undefined} className={isAbovePlayer ? `${SIZE_CLASS[size]} ${styles.abovePlayer}` : SIZE_CLASS[size]} style={isAbovePlayer ? { '--player-room': `${playerRoom}px` } as React.CSSProperties : undefined} aria-labelledby={titleId} aria-describedby={isMessage ? bodyId : undefined} onCancel={handleCancel} onKeyDown={canClose ? undefined : holdOpen}>
      <LiveRegions />
      <div className={styles.head}>
        <h2 id={titleId} className={styles.title}>{title}</h2>
        {showClose && <button type="button" className={`${controls.iconButton} ${styles.close}`} aria-label="Close" onClick={onClose}><CloseIcon /></button>}
      </div>
      <ScrollBox id={bodyId} className={styles.body}>{children}</ScrollBox>
      {footer && <div className={styles.footer}>{footer}</div>}
      {player}
    </dialog>
  );
};
