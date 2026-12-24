import { useAnnounced } from '../../../components/Announcer/useAnnounce';
import { CloseIcon } from '../../../components/icons/icons';
import controls from '../../../styles/controls.module.css';
import desktop from '../../styles/controls.module.css';
import { removedText } from '../../utils/bookRemoval';
import type { ToastPlacement } from '../../../utils/toastPlacement';
import toast from '../../../components/ToastCard/ToastCard.module.css';
import { ToastCard } from '../../../components/ToastCard/ToastCard';

interface BookRemovedToastProps {
  /** At least one. */
  titles: readonly string[];
  placement: ToastPlacement;
  onUndo: () => void;
  onDismiss: () => void;
}

/** These books left the library and can still be brought back; the parent ends the undo time. */
export const BookRemovedToast = ({ titles, placement, onUndo, onDismiss }: BookRemovedToastProps) => {
  const text = removedText(titles);
  useAnnounced(text, false);
  return (
    <ToastCard placement={placement}>
      <div className={toast.head}>
        <span className={toast.title}>{text}</span>
        <button type="button" className={`${controls.iconButton} ${toast.dismiss}`} aria-label="Dismiss" onClick={onDismiss}><CloseIcon /></button>
      </div>
      <div className={desktop.actions}><button type="button" className={controls.button} onClick={onUndo}>{titles.length === 1 ? 'Undo' : 'Undo all'}</button></div>
    </ToastCard>
  );
};
