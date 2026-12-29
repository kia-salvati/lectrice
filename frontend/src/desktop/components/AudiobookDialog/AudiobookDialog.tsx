import { ModalDialog } from '../../../components/ModalDialog/ModalDialog';
import { readAloudSetting, usePauses } from '../../../hooks/settings';
import { useStoredSetting } from '../../../hooks/storedSetting';
import { useAudioExport } from '../../../hooks/useAudioExport';
import { exportContext } from '../../../pages/ReaderPage/exportContext';
import type { ReaderShell } from '../../../pages/ReaderPage/readerShell';
import { usePlayer } from '../../../player/playerStore';
import type { Speech } from '../../../player/useSpeech';
import type { DocumentId, ReadingProgress } from '../../../types/document';
import { lengthLeft, secondsToHear } from '../../../utils/timeLeft';
import styles from './AudiobookDialog.module.css';

interface AudiobookDialogProps {
  documentId: DocumentId;
  title: string;
  /** Of the whole book: known for one that nobody has begun. The player knows it of the heard one. */
  length: ReadingProgress | null;
  speech: Speech;
  onClose: () => void;
  /** The reader's own export panel. */
  children: ReaderShell['renderExportPanel'];
}

/** "Make an audiobook…" in the library: a book's export while it is neither open nor heard. */
export const AudiobookDialog = ({ documentId, title, length, speech, onClose, children }: AudiobookDialogProps) => {
  const exportState = useAudioExport(documentId, speech.engine.version, speech.engine.checkAgain);
  const [readAloud] = useStoredSetting(readAloudSetting);
  const pauses = usePauses();
  const heardLength = usePlayer(({ heard, playback }) => (heard?.document.id === documentId ? playback?.order.lengthFrom[0] ?? null : null));
  const whole = heardLength ?? (length && lengthLeft(length, readAloud));
  return (
    <ModalDialog title={`Audiobook of “${title}”`} onClose={onClose}>
      <div className={styles.panel}>{children(exportContext({ exportState, speech, readAloud, pauses, bookSeconds: whole && secondsToHear(whole, { pauses, rate: 1 }) }))}</div>
    </ModalDialog>
  );
};
