import { useAnnounced } from '../../../components/Announcer/useAnnounce';
import { CloseIcon, WarningIcon } from '../../../components/icons/icons';
import controls from '../../../styles/controls.module.css';
import type { CommandFailure } from '../../hooks/useCommandErrors';
import type { ToastPlacement } from '../../../utils/toastPlacement';
import toast from '../../../components/ToastCard/ToastCard.module.css';
import { ToastCard } from '../../../components/ToastCard/ToastCard';

interface CommandErrorToastProps {
  failure: CommandFailure;
  placement: ToastPlacement;
  onDismiss: () => void;
}

/** Something the user asked for didn't happen: what, and the app's reason. Stays until dismissed. */
export const CommandErrorToast = ({ failure, placement, onDismiss }: CommandErrorToastProps) => {
  useAnnounced(failure.title, true);
  return (
    <ToastCard placement={placement}>
      <div className={toast.head}>
        <span className={`${toast.title} ${toast.error}`}><WarningIcon />{failure.title}</span>
        <button type="button" className={`${controls.iconButton} ${toast.dismiss}`} aria-label="Dismiss" onClick={onDismiss}><CloseIcon /></button>
      </div>
      <p>{failure.message}</p>
    </ToastCard>
  );
};
