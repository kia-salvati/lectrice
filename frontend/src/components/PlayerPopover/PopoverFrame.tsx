import { roomAtTop, useReservedRoom } from '../../hooks/reservedRoom';
import styles from './PlayerPopover.module.css';

interface PopoverFrameProps extends Pick<React.ComponentPropsWithoutRef<'div'>, 'onKeyDown'> {
  /** For aria-controls on the "more" button. */
  id: string;
  label: string;
  children: React.ReactNode;
}

/** Stands on the pill and ends below the strip, or a toast under it. */
export const PopoverFrame = ({ id, label, onKeyDown, children }: PopoverFrameProps) => {
  const roomForToast = useReservedRoom(roomAtTop);
  return (
    <div id={id} className={styles.popover} style={{ maxHeight: `calc(100dvh - 6rem - max(var(--strip-height), ${roomForToast}px))` }} role="group" aria-label={label} onKeyDown={onKeyDown}>
      {children}
    </div>
  );
};
