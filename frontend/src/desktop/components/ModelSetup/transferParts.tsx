import { NoticeBox } from '../../../components/NoticeBox/NoticeBox';
import controls from '../../../styles/controls.module.css';
import type { ModelTransfer, TransferErrorName, TransferSource } from '../../commands/types';
import desktop from '../../styles/controls.module.css';
import { formatApproxTimeLeft, formatProgressMb, formatRetryIn, formatSpeed, percentOf } from '../../utils/format';
import { brokenCopyText, importText } from '../../utils/importText';
import { alreadyInstalledText } from '../../utils/modelName';
import { bundleById, smallerThatFits } from '../../utils/modelSetup';
import { IMPORT_NOT_INSTALLED, downloadFailedText, stoppedText, waitingText } from '../../utils/transferText';
import { ProgressBar } from '../ProgressBar/ProgressBar';
import { BAR_LABEL, DOWNLOADING_HEADING } from './labels';
import type { ModelSetupProps } from './ModelSetup';
import styles from './ModelSetup.module.css';
import { CancelButton, Collapsed, ImportControl, ModelTitle, NoSpaceBox, Progress } from './SetupPieces';

/** Heading, main block and action buttons; the column renders them in that order. */
export interface SetupParts { heading?: string; main: React.ReactNode; actions?: React.ReactNode; }

type RunningTransfer = Exclude<ModelTransfer, { kind: 'none' }>;
type FailedTransfer = Extract<ModelTransfer, { kind: 'failed' }>;

export const primary = `${controls.button} ${controls.primary}`;

const failedParts = (props: ModelSetupProps, transfer: FailedTransfer): SetupParts => {
  const bundle = bundleById(props.status, transfer.bundleId);
  const smaller = smallerThatFits(props.status, bundle);
  const copy = importText(props.importKind, props.status.bundles);
  const importAgain = () => props.onImport(props.importKind);
  const tryAgain = <button type="button" className={primary} onClick={bundle === null ? importAgain : () => props.onDownload(bundle.id)}>Try again</button>;
  const pickAnother = <button type="button" className={primary} onClick={importAgain}>{copy.pickAnother}</button>;
  const collapsed = bundle && <Collapsed bundle={bundle} />;
  const title = bundle && <ModelTitle bundle={bundle} />;
  const stoppedHeading = stoppedText(transfer);
  const downloadFailed: SetupParts = { heading: stoppedHeading, main: <>{collapsed}<NoticeBox kind="error"><p>{downloadFailedText(transfer)}</p></NoticeBox></>, actions: tryAgain };
  const unreadable: SetupParts = { main: <>{title}<NoticeBox kind="error"><p>{copy.unreadable}</p></NoticeBox></>, actions: pickAnother };
  const noSpace = (heading?: string): SetupParts => ({
    heading,
    main: <>{collapsed}<NoSpaceBox status={props.status} bundle={bundle} smaller={smaller} /></>,
    actions: <>{tryAgain}{smaller && <button type="button" className={controls.button} onClick={() => props.onDownload(smaller.id)}>Download {smaller.displayName} instead</button>}</>,
  });

  const BY_ERROR: Record<TransferSource, Record<TransferErrorName, SetupParts>> = {
    download: {
      ModelChecksumMismatch: { ...downloadFailed, actions: <>{tryAgain}<ImportControl status={props.status} onImport={props.onImport} /></> },
      ModelDownloadFailed: downloadFailed,
      FileUnreadable: downloadFailed,
      StorageFailed: downloadFailed,
      StorageFull: noSpace(stoppedHeading),
    },
    import: {
      ModelChecksumMismatch: {
        main: <>{title}<NoticeBox kind="error"><p>{bundle === null ? copy.notAModel : brokenCopyText(bundle)}</p></NoticeBox></>,
        actions: <>{pickAnother}<button type="button" className={desktop.textButton} onClick={() => props.onOpenLink('modelDownloads')}>Where do I get it?</button></>,
      },
      FileUnreadable: unreadable,
      ModelDownloadFailed: unreadable,
      StorageFailed: { main: <>{title}<NoticeBox kind="error"><p>{IMPORT_NOT_INSTALLED}</p></NoticeBox></>, actions: pickAnother },
      StorageFull: noSpace(),
    },
  };
  const parts = BY_ERROR[transfer.source][transfer.error];
  // Both clear the failure, so the column shows the choice again.
  const giveUp = transfer.source === 'download'
    ? <CancelButton onCancel={props.onCancel} />
    : <button type="button" className={desktop.textButton} onClick={props.onCancel}>Don't import</button>;
  return { ...parts, actions: <>{parts.actions}{giveUp}</> };
};

/** The setup column while a download or an import runs, waits or has failed. */
export const transferParts = (props: ModelSetupProps, transfer: RunningTransfer): SetupParts => {
  const pauseButton = <button type="button" className={controls.button} onClick={props.onPause}>Pause</button>;
  const cancelButton = <CancelButton onCancel={props.onCancel} />;
  switch (transfer.kind) {
    case 'starting':
      return { heading: DOWNLOADING_HEADING, main: <Progress bundle={bundleById(props.status, transfer.bundleId)} transfer={null}><p>Starting…</p></Progress>, actions: <>{pauseButton}{cancelButton}</> };
    case 'downloading': {
      const progressText = `${formatProgressMb(transfer.doneBytes, transfer.totalBytes)} · ${percentOf(transfer.doneBytes, transfer.totalBytes)} %`;
      const speedText = transfer.bytesPerSecond === null ? null : `${formatSpeed(transfer.bytesPerSecond)} · ${formatApproxTimeLeft((transfer.totalBytes - transfer.doneBytes) / transfer.bytesPerSecond)}`;
      return {
        heading: DOWNLOADING_HEADING,
        main: (
          <Progress bundle={bundleById(props.status, transfer.bundleId)} transfer={transfer}>
            <p>{progressText}</p>
            {speedText && <p className={desktop.muted}>{speedText}</p>}
            <p className={desktop.muted}>You can open a PDF meanwhile. The download keeps going.</p>
          </Progress>
        ),
        actions: (
          <>
            {pauseButton}
            <div className={`${desktop.actions} ${desktop.centered}`}>
              {cancelButton}
              <ImportControl status={props.status} onImport={props.onImport} />
              <button type="button" className={desktop.textButton} onClick={props.onGoToLibrary}>Meanwhile, open a PDF</button>
            </div>
          </>
        ),
      };
    }
    case 'retrying':
      return { heading: DOWNLOADING_HEADING, main: <Progress bundle={bundleById(props.status, transfer.bundleId)} transfer={transfer}><p>Part of the download was damaged. Downloading it again…</p></Progress>, actions: <>{pauseButton}{cancelButton}</> };
    case 'paused':
      return {
        heading: DOWNLOADING_HEADING,
        main: <Progress bundle={bundleById(props.status, transfer.bundleId)} transfer={transfer}><p>Paused · {formatProgressMb(transfer.doneBytes, transfer.totalBytes)}</p></Progress>,
        actions: <><button type="button" className={primary} onClick={() => props.onDownload(transfer.bundleId)}>Resume</button>{cancelButton}</>,
      };
    case 'waitingForNetwork':
      return {
        heading: DOWNLOADING_HEADING,
        main: (
          <Progress bundle={bundleById(props.status, transfer.bundleId)} transfer={transfer}>
            <p>{waitingText(transfer)} Lectrice tries again by itself.</p>
            <p className={desktop.muted}>Trying again in {formatRetryIn(transfer.retryInSeconds)}</p>
          </Progress>
        ),
        actions: <><button type="button" className={controls.button} onClick={() => props.onDownload(transfer.bundleId)}>Try now</button>{cancelButton}</>,
      };
    case 'verifying': {
      const bundle = bundleById(props.status, transfer.bundleId);
      const text = transfer.source === 'import' ? importText(props.importKind, props.status.bundles)[transfer.stage] : transfer.stage === 'unpacking' ? 'Unpacking…' : 'Checking the download…';
      return {
        heading: transfer.source === 'download' ? DOWNLOADING_HEADING : undefined,
        main: (
          <div className={styles.stack}>
            {bundle && (transfer.source === 'download' ? <Collapsed bundle={bundle} /> : <ModelTitle bundle={bundle} />)}
            <p>{text}</p>
            <ProgressBar percent={null} label={BAR_LABEL} />
          </div>
        ),
        actions: transfer.source === 'import' ? cancelButton : undefined,
      };
    }
    case 'alreadyInstalled':
      return {
        main: <p>{alreadyInstalledText(bundleById(props.status, transfer.bundleId))}</p>,
        actions: <button type="button" className={desktop.textButton} onClick={props.onCancel}>Dismiss</button>,
      };
    case 'failed':
      return failedParts(props, transfer);
  }
};
