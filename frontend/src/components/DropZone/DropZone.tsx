import { useCallback, useEffect, useRef } from 'react';
import { MAX_FILES_AT_ONCE } from '../../config/constants';
import type { ImportFailure, ImportState } from '../../hooks/importQueue';
import { useAfterFileDialog } from '../../hooks/useAfterFileDialog';
import { useEscapeKey } from '../../hooks/useEscapeKey';
import controls from '../../styles/controls.module.css';
import { progressText, tooManyText } from '../../utils/importQueueText';
import { useAnnounced } from '../Announcer/useAnnounce';
import styles from './DropZone.module.css';
import { ImportReport } from './ImportReport';
import { importErrorCopy } from './importErrorCopy';

interface DropZoneProps {
  importState: ImportState;
  isDragging: boolean;
  maxUploadMb: number;
  onFilesChosen: (files: File[]) => void;
  onSkip: () => void;
  onCancelAll: () => void;
}

const zoneClass = (isDragging: boolean): string => (isDragging ? `${styles.drop} ${styles.dragging}` : styles.drop);

/** One PDF is being read, and there is no other. */
const ReadingOne = ({ fileName, isDragging, onCancel }: { fileName: string; isDragging: boolean; onCancel: () => void }) => {
  const title = `Reading ${fileName}…`;
  useAnnounced(title);
  useEscapeKey(onCancel);
  return (
    <div className={zoneClass(isDragging)}>
      <h2 className={styles.title}>{title}</h2>
      <p className={styles.text}>Extracting the text and cleaning out headers, page numbers, citation markers and reference lists. Footnotes are kept.</p>
      <progress className={styles.progress} aria-label="Preparing document" />
      <button type="button" className={controls.button} onClick={onCancel}>Cancel</button>
    </div>
  );
};

interface ReadingSeveralProps extends Pick<DropZoneProps, 'isDragging' | 'onSkip' | 'onCancelAll'> { state: Extract<ImportState, { phase: 'importing' }>; }

/** No Escape here: one stray key would throw away the whole queue. */
const ReadingSeveral = ({ state, isDragging, onSkip, onCancelAll }: ReadingSeveralProps) => {
  const { fileName, number, total, leftOut } = state;
  const title = `Reading ${fileName}…`;
  const countText = progressText(number, total);
  useAnnounced(`${title} ${countText}`);
  return (
    <div className={zoneClass(isDragging)}>
      <h2 className={styles.title}>{title}</h2>
      <p className={styles.text}>{countText}</p>
      {/* Half of the running file counts, so the bar is never empty while the first one is read. */}
      <progress className={styles.progress} aria-label="Adding PDFs" aria-valuetext={countText} value={number - .5} max={total} />
      {leftOut > 0 && <p className={styles.muted}>{tooManyText(MAX_FILES_AT_ONCE)}</p>}
      <div className={styles.actions}>
        <button type="button" className={controls.button} onClick={onSkip}>Skip this one</button>
        <button type="button" className={controls.button} onClick={onCancelAll}>Cancel all</button>
      </div>
    </div>
  );
};

const ImportFailed = ({ failure, isDragging, onChoose }: { failure: ImportFailure; isDragging: boolean; onChoose: () => void }) => {
  const copy = importErrorCopy(failure.error);
  return (
    <div className={`${zoneClass(isDragging)} ${styles.err}`} role="alert">
      <h2 className={styles.title}>{copy.title}</h2>
      <p className={styles.text}><b>{failure.fileName}</b> {copy.body}</p>
      <button type="button" className={controls.button} onClick={onChoose}>Choose another PDF</button>
    </div>
  );
};

/** Where PDFs come in: the drop zone, the queue while it runs, and what went wrong. */
export const DropZone = ({ importState, isDragging, maxUploadMb, onFilesChosen, onSkip, onCancelAll }: DropZoneProps) => {
  const inputRef = useRef<HTMLInputElement>(null);
  const openButtonRef = useRef<HTMLButtonElement>(null);
  const takesFocusBackRef = useRef(false);
  const afterFileDialog = useAfterFileDialog();
  const { phase } = importState;

  // The reading card goes with its buttons. After a cancel, or if one of them had the focus, the keyboard goes on from where the import was started.
  useEffect(() => {
    if (phase === 'importing' || !takesFocusBackRef.current) return;
    takesFocusBackRef.current = false;
    openButtonRef.current?.focus({ preventScroll: true });
  }, [phase]);

  const cancelAll = useCallback(() => {
    takesFocusBackRef.current = true;
    onCancelAll();
  }, [onCancelAll]);
  const openDialog = () => inputRef.current?.click();

  if (importState.phase === 'opening') return <ReadingOne fileName={importState.fileName} isDragging={false} onCancel={onCancelAll} />;
  if (importState.phase === 'importing') {
    return (
      <div onFocus={() => { takesFocusBackRef.current = true; }} onBlur={() => { takesFocusBackRef.current = false; }}>
        {importState.total === 1
          ? <ReadingOne fileName={importState.fileName} isDragging={isDragging} onCancel={cancelAll} />
          : <ReadingSeveral state={importState} isDragging={isDragging} onSkip={onSkip} onCancelAll={cancelAll} />}
      </div>
    );
  }

  const onlyFailure = importState.phase === 'ended' && importState.total === 1 && importState.leftOut === 0 ? importState.failures[0] : undefined;
  return (
    <>
      {importState.phase === 'ended' && !onlyFailure && <ImportReport total={importState.total} failures={importState.failures} leftOut={importState.leftOut} />}
      {onlyFailure ? <ImportFailed failure={onlyFailure} isDragging={isDragging} onChoose={openDialog} /> : (
        <div className={zoneClass(isDragging)}>
          <h2 className={styles.title}>Open a PDF to start listening</h2>
          <p className={styles.text}>Lectrice extracts the text, removes running headers, page numbers, citation markers and reference lists, keeps footnotes as small notes, and reads the text aloud with a local voice. Nothing leaves this computer.</p>
          <button ref={openButtonRef} type="button" className={`${controls.button} ${controls.primary}`} onClick={openDialog}>Open PDF…</button>
          <p className={styles.muted}>or drop files anywhere in this window · PDFs with a text layer, up to {maxUploadMb} MB</p>
        </div>
      )}
      <input
        ref={inputRef}
        type="file"
        accept="application/pdf,.pdf"
        multiple
        hidden
        onChange={(event) => {
          // A copy: the list empties with the reset below.
          const files = Array.from(event.target.files ?? []);
          if (files.length > 0) afterFileDialog(() => onFilesChosen(files));
          // Reset so choosing the same files again still fires a change.
          event.target.value = '';
        }}
      />
    </>
  );
};
