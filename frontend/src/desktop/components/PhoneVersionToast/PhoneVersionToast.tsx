import { useAnnounced } from '../../../components/Announcer/useAnnounce';
import { CloseIcon, WarningIcon } from '../../../components/icons/icons';
import controls from '../../../styles/controls.module.css';
import type { PhoneHelperStatus } from '../../commands/types';
import { versionToastText } from '../../utils/phoneHelper';
import type { ToastPlacement } from '../../../utils/toastPlacement';
import toast from '../../../components/ToastCard/ToastCard.module.css';
import { ToastCard } from '../../../components/ToastCard/ToastCard';

interface PhoneVersionToastProps {
  mismatch: NonNullable<PhoneHelperStatus['versionMismatch']>;
  placement: ToastPlacement;
  onDismiss: () => void;
}

/** P4: the phone and this computer run versions that can't work together; says which one to update. */
export const PhoneVersionToast = ({ mismatch, placement, onDismiss }: PhoneVersionToastProps) => {
  const text = versionToastText(mismatch);
  useAnnounced(text.title);
  return (
    <ToastCard placement={placement}>
      <div className={toast.head}>
        <span className={`${toast.title} ${toast.error}`}><WarningIcon />{text.title}</span>
        <button type="button" className={`${controls.iconButton} ${toast.dismiss}`} aria-label="Dismiss" onClick={onDismiss}><CloseIcon /></button>
      </div>
      <p>{text.body}</p>
    </ToastCard>
  );
};
