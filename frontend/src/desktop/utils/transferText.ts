import type { ModelTransfer, TransferSource, TransferStep, WaitReason } from '../commands/types.ts';

/** The library's strip: what is under way, and that it stopped. */
export const STRIP_TEXT: Record<TransferSource, { underWay: string; stopped: string }> = {
  download: { underWay: 'Downloading the voice', stopped: 'The voice download stopped' },
  import: { underWay: 'Importing the voice model', stopped: "The voice model wasn't imported" },
};

type FailedTransfer = Extract<ModelTransfer, { kind: 'failed' }>;
type WaitingTransfer = Extract<ModelTransfer, { kind: 'waitingForNetwork' }>;

const HELD_FILES = 'Another program, such as a virus scanner, may be using the files. Try again in a moment';
const AFTER_DOWNLOAD: Partial<Record<TransferStep, string>> = { unpack: 'unpacking', install: 'installing' };

/** Says in a few words that a download or an import ended without a voice: the strip, and the setup screen's heading of a download. */
export const stoppedText = ({ source, step }: Pick<FailedTransfer, 'source' | 'step'>): string => (source === 'download' && step in AFTER_DOWNLOAD ? "The voice couldn't be installed" : STRIP_TEXT[source].stopped);

/** What went wrong with a download, naming the step that failed. A full disk has its own message with the numbers. */
export const downloadFailedText = ({ error, step }: Pick<FailedTransfer, 'error' | 'step'>): string => {
  const lateStep = AFTER_DOWNLOAD[step];
  if (lateStep !== undefined) return `The download is complete, but ${lateStep} it failed. ${HELD_FILES}; it won't be downloaded again.`;
  if (step === 'request') return "The download failed: the server doesn't have this file, or refuses to send it. If it fails again later, look for a newer Lectrice (Settings → About), or import the model file.";
  if (step === 'connection') return 'The download stopped: the connection to the download server failed several times. What was loaded is kept, so “Try again” goes on from there. If it stops again, try another network or turn off a VPN, or import the model file.';
  switch (error) {
    case 'ModelChecksumMismatch':
      return 'The download was damaged twice, so Lectrice stopped. Check your connection and try again.';
    case 'StorageFailed':
      return "Lectrice couldn't save the download on this drive. Check that the drive can be written to, then try again.";
    default:
      return 'The download failed: the download server has a problem. Try again in a few minutes.';
  }
};

/** An import whose file was right, but whose files couldn't be written. */
export const IMPORT_NOT_INSTALLED = `Installing the voice model failed. ${HELD_FILES}.`;

const WAITING: Record<WaitReason, string> = {
  unreachable: "The download server can't be reached.",
  stalled: 'The connection got stuck.',
  cut: 'The connection was lost.',
  server: 'The download server has a problem.',
};

/** Why a download waits before its next try. */
export const waitingText = ({ reason }: Pick<WaitingTransfer, 'reason'>): string => WAITING[reason];
