import { useAnnounced } from '../../../components/Announcer/useAnnounce';
import { WaitIcon } from '../../../components/icons/icons';
import { ModalDialog } from '../../../components/ModalDialog/ModalDialog';
import controls from '../../../styles/controls.module.css';
import type { VoiceTrouble } from '../../commands/types';
import desktop from '../../styles/controls.module.css';
import { NO_VOICE_HEADING, downloadHelps, voiceTroubleText } from '../../utils/engineText';

interface NoVoiceDialogProps {
  trouble: VoiceTrouble | null;
  /** A try is under way: that takes seconds. */
  isTrying: boolean;
  onTryAgain: () => void;
  /** Null: there is nothing that could be downloaded now. */
  onDownload: (() => void) | null;
  onClose: () => void;
}

const TRYING_TEXT = 'Starting the voice…';

/** The one window when the voice can't be started: why, and what helps. The button that helps most comes last, in the main colour. */
export const NoVoiceDialog = ({ trouble, isTrying, onTryAgain, onDownload, onClose }: NoVoiceDialogProps) => {
  const text = isTrying ? TRYING_TEXT : voiceTroubleText(trouble);
  useAnnounced(text);
  const helps = onDownload === null ? 'no' : downloadHelps(trouble);
  const look = (isMain: boolean) => (isMain ? `${controls.button} ${controls.primary}` : controls.button);
  // Not `disabled`: the focus stays on the one that was pressed.
  const tryAgain = <button key="tryAgain" type="button" className={look(helps !== 'first')} aria-disabled={isTrying} onClick={isTrying ? undefined : onTryAgain}>Try again</button>;
  const download = helps !== 'no' && <button key="download" type="button" className={look(helps === 'first')} aria-disabled={isTrying} onClick={isTrying ? undefined : onDownload ?? undefined}>Download the voice again</button>;
  return (
    <ModalDialog title={NO_VOICE_HEADING} isMessage isNotice onClose={onClose} footer={helps === 'first' ? <>{tryAgain}{download}</> : <>{download}{tryAgain}</>}>
      <p className={desktop.actions}>{isTrying && <span className={`${desktop.ok} ${desktop.spin}`}><WaitIcon /></span>}<span>{text}</span></p>
    </ModalDialog>
  );
};
