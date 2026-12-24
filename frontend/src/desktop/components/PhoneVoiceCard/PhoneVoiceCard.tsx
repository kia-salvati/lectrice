import { useAnnounced } from '../../../components/Announcer/useAnnounce';
import controls from '../../../styles/controls.module.css';
import type { PhoneModelRequest } from '../../commands/types';
import desktop from '../../styles/controls.module.css';
import { formatMb } from '../../utils/format';
import type { ToastPlacement } from '../../../utils/toastPlacement';
import { ToastCard } from '../../../components/ToastCard/ToastCard';

interface PhoneVoiceCardProps {
  request: PhoneModelRequest;
  placement: ToastPlacement;
  onDownload: () => void;
  onNotNow: () => void;
}

/** P3: a phone uses a voice this computer doesn't have; shown on any screen, centred above the pill, or at the top of the window while the "More controls" panel is open. */
export const PhoneVoiceCard = ({ request, placement, onDownload, onNotNow }: PhoneVoiceCardProps) => {
  const question = `Your phone uses the ${request.displayName} voice (${request.modelName}). Download it here (${formatMb(request.downloadBytes)}) so this computer can help?`;
  useAnnounced(question);
  return (
    <ToastCard placement={placement}>
      <p>{question}</p>
      <div className={desktop.actions}>
        <button type="button" className={`${controls.button} ${controls.primary}`} onClick={onDownload}>Download</button>
        <button type="button" className={desktop.textButton} onClick={onNotNow}>Not now</button>
      </div>
    </ToastCard>
  );
};
