import controls from '../../../styles/controls.module.css';
import type { ModelStatus, ModelTransfer } from '../../commands/types';
import desktop from '../../styles/controls.module.css';
import { formatProgressMb, percentOf } from '../../utils/format';
import { alreadyInstalledText, withModelTitle } from '../../utils/modelName';
import { bundleById } from '../../utils/modelSetup';
import { STRIP_TEXT, stoppedText, waitingText } from '../../utils/transferText';
import { ProgressBar } from '../ProgressBar/ProgressBar';
import styles from './VoiceStrip.module.css';

interface VoiceStripProps {
  status: ModelStatus;
  /** "Not now" was chosen earlier: the strip offers the setup screen again. */
  onGetVoice: () => void;
  onResume: () => void;
  /** Back to the setup column, which shows the download in full. */
  onDetails: () => void;
  /** Stops a running import, or clears a failed or already-installed one, so the strip stops telling about it. */
  onDismiss: () => void;
}

type ProgressingTransfer = Extract<ModelTransfer, { doneBytes: number }>;

const DetailsButton = ({ onDetails }: Pick<VoiceStripProps, 'onDetails'>) => <button type="button" className={desktop.textButton} onClick={onDetails}>Details</button>;

/** "Downloading the voice: Fast · Kokoro 82M v1.0 · 41 %" with the small bar; `transfer` null while nothing is measurable yet. */
const UnderWay = ({ what, text, transfer, onDetails, onCancel }: { what: string; text: string; transfer: ProgressingTransfer | null; onCancel?: () => void } & Pick<VoiceStripProps, 'onDetails'>) => (
  <div className={styles.strip}>
    <span className={styles.left}>
      <span>{what} · {text}</span>
      <span className={styles.bar}>
        <ProgressBar percent={transfer && percentOf(transfer.doneBytes, transfer.totalBytes)} valueText={transfer ? formatProgressMb(transfer.doneBytes, transfer.totalBytes) : undefined} label="Voice download" size="small" />
      </span>
    </span>
    <span className={desktop.actions}>
      <DetailsButton onDetails={onDetails} />
      {onCancel && <button type="button" className={desktop.textButton} onClick={onCancel}>Cancel</button>}
    </span>
  </div>
);

const percentText = (transfer: ProgressingTransfer): string => `${percentOf(transfer.doneBytes, transfer.totalBytes)} %`;

const TransferStrip = ({ status, transfer, onResume, onDetails, onDismiss }: { transfer: Exclude<ModelTransfer, { kind: 'none' }> } & Pick<VoiceStripProps, 'status' | 'onResume' | 'onDetails' | 'onDismiss'>) => {
  const bundle = bundleById(status, transfer.bundleId);
  const downloading = withModelTitle(STRIP_TEXT.download.underWay, bundle);
  switch (transfer.kind) {
    case 'starting':
      return <UnderWay what={downloading} text="Starting…" transfer={null} onDetails={onDetails} />;
    case 'verifying':
      return <UnderWay what={withModelTitle(STRIP_TEXT[transfer.source].underWay, bundle)} text={transfer.stage === 'unpacking' ? 'Unpacking…' : 'Checking…'} transfer={null} onDetails={onDetails} onCancel={transfer.source === 'import' ? onDismiss : undefined} />;
    case 'downloading':
    case 'retrying':
      return <UnderWay what={downloading} text={percentText(transfer)} transfer={transfer} onDetails={onDetails} />;
    case 'waitingForNetwork':
      return <UnderWay what={downloading} text={`${percentText(transfer)} · ${waitingText(transfer)} Trying again…`} transfer={transfer} onDetails={onDetails} />;
    case 'paused':
      return (
        <div className={styles.strip}>
          <span>{withModelTitle('Voice download paused', bundle)} · {percentText(transfer)}</span>
          <span className={desktop.actions}>
            <button type="button" className={controls.button} onClick={onResume}>Resume</button>
            <DetailsButton onDetails={onDetails} />
          </span>
        </div>
      );
    case 'failed':
      return (
        <div className={`${styles.strip} ${styles.error}`} role="alert">
          <span>{withModelTitle(stoppedText(transfer), bundle)}</span>
          <span className={desktop.actions}>
            <DetailsButton onDetails={onDetails} />
            {transfer.source === 'import' && <button type="button" className={desktop.textButton} onClick={onDismiss}>Dismiss</button>}
          </span>
        </div>
      );
    case 'alreadyInstalled':
      return (
        <div className={styles.strip}>
          <span>{alreadyInstalledText(bundle)}</span>
          <span className={desktop.actions}><button type="button" className={desktop.textButton} onClick={onDismiss}>Dismiss</button></span>
        </div>
      );
  }
};

/** Under the library header while the voice is missing or on its way; nothing once a bundle is installed. */
export const VoiceStrip = ({ status, onGetVoice, onResume, onDetails, onDismiss }: VoiceStripProps) => {
  if (status.transfer.kind !== 'none') return <TransferStrip status={status} transfer={status.transfer} onResume={onResume} onDetails={onDetails} onDismiss={onDismiss} />;
  if (status.bundles.some((bundle) => bundle.installed)) return null;
  return (
    <div className={styles.strip}>
      <span>No voice yet: Lectrice can show your PDFs but can't read them aloud.</span>
      <span className={desktop.actions}><button type="button" className={controls.button} onClick={onGetVoice}>Get the voice</button></span>
    </div>
  );
};
