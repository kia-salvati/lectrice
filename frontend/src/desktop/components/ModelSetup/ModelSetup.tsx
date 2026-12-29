import { LibraryHeader } from '../../../components/LibraryHeader/LibraryHeader';
import { NoticeBox } from '../../../components/NoticeBox/NoticeBox';
import { PlayerRoom } from '../../../components/PlayerRoom/PlayerRoom';
import { useEscapeKey } from '../../../hooks/useEscapeKey';
import controls from '../../../styles/controls.module.css';
import type { LinkId, ModelBundle, ModelBundleId, ModelImportKind, ModelStatus } from '../../commands/types';
import { RECOMMENDED_VARIANT, VARIANT_NOTE } from '../../config';
import desktop from '../../styles/controls.module.css';
import { NO_VOICE_HEADING, downloadHelps, voiceTroubleText } from '../../utils/engineText';
import { formatMb, formatSpace } from '../../utils/format';
import { modelBuildLine } from '../../utils/modelName';
import { bundleById, installPhase, isTransferBusy, setupNeedsWayBack, sharedVoiceCount } from '../../utils/modelSetup';
import type { InstallPhase } from '../../utils/modelSetup';
import { DefaultVoiceSample } from '../SampleCard/DefaultVoiceSample';
import styles from './ModelSetup.module.css';
import { ActiveModel, ImportControl } from './SetupPieces';
import { primary, transferParts } from './transferParts';
import type { SetupParts } from './transferParts';

export interface ModelSetupProps {
  status: ModelStatus;
  selectedBundleId: ModelBundleId | null;
  onSelect: (bundleId: ModelBundleId) => void;
  /** Download, Resume, Try now, Try again and "Download Smaller instead" all (re)start a bundle's download. */
  onDownload: (bundleId: ModelBundleId) => void;
  onPause: () => void;
  onCancel: () => void;
  /** "Model file (.tar.bz2)…" or "Unpacked model folder…" from the import menu; also "Pick another file/folder…". */
  onImport: (kind: ModelImportKind) => void;
  /** Which kind the running or failed import asked for: the shell reports both as `source: 'import'`. */
  importKind: ModelImportKind;
  onNotNow: () => void;
  /** "Meanwhile, open a PDF" and "Go to library": the library, whose strip follows the download. */
  onGoToLibrary: () => void;
  onOpenPdf: () => void;
  /** The voice couldn't start: load it again. */
  onRetryEngine: () => void;
  /** Back to the choice after a failed start. */
  onDownloadAgain: () => void;
  onOpenLink: (linkId: LinkId) => void;
}

const INTRO = "Lectrice reads with a natural voice that runs on this computer. It's a one-time download. After that everything works offline, and your books never leave this computer.";
const RadioCard = ({ bundle, checked, onSelect }: { bundle: ModelBundle; checked: boolean; onSelect: () => void }) => (
  <label className={styles.card}>
    <input type="radio" name="model" value={bundle.id} checked={checked} onChange={onSelect} />
    <span className={styles.name}>{bundle.displayName}</span>
    <span className={styles.build}>{modelBuildLine(bundle)}</span>
    <span className={styles.sizes}>{formatMb(bundle.downloadBytes)} download</span>
    <span className={styles.note}>{VARIANT_NOTE[bundle.variant]}</span>
  </label>
);

const choosingParts = (props: ModelSetupProps): SetupParts => {
  const { status, selectedBundleId } = props;
  const selected = bundleById(status, selectedBundleId);
  const voiceCount = sharedVoiceCount(status.bundles);
  const recommended = status.bundles.find((bundle) => bundle.variant === RECOMMENDED_VARIANT) ?? null;
  return {
    heading: 'Choose a voice to get started',
    main: (
      <>
        <p>{INTRO}</p>
        <div className={styles.cards} role="radiogroup" aria-label="Model">
          {status.bundles.map((bundle) => <RadioCard key={bundle.id} bundle={bundle} checked={bundle.id === selectedBundleId} onSelect={() => props.onSelect(bundle.id)} />)}
        </div>
        <div className={styles.stack}>
          {recommended && <p>Not sure? Pick {recommended.displayName}.</p>}
          <p>{voiceCount === null ? '' : `All have the same ${voiceCount} English voices. `}You can switch later in Settings.</p>
          {status.freeBytes !== null && <p className={desktop.muted}>Free space on this drive: {formatSpace(status.freeBytes)}</p>}
        </div>
      </>
    ),
    actions: (
      <>
        {selected
          ? <button type="button" className={primary} onClick={() => props.onDownload(selected.id)}>Download {formatMb(selected.downloadBytes)}</button>
          : <button type="button" className={primary} disabled>Choose a model</button>}
        <div className={`${desktop.actions} ${desktop.centered}`}>
          <ImportControl status={status} onImport={props.onImport} />
          <button type="button" className={desktop.textButton} onClick={props.onNotNow}>Not now, just read</button>
        </div>
      </>
    ),
  };
};

const PHASE_PARTS: Record<InstallPhase, (props: ModelSetupProps) => SetupParts> = {
  choosing: choosingParts,
  engineLoading: (props) => ({ heading: 'Starting the voice…', main: <><ActiveModel status={props.status} /><DefaultVoiceSample isStarting /></> }),
  engineFailed: (props) => ({
    heading: NO_VOICE_HEADING,
    main: <><ActiveModel status={props.status} /><NoticeBox kind="error"><p>{voiceTroubleText(props.status.engineTrouble)}</p></NoticeBox></>,
    actions: downloadHelps(props.status.engineTrouble) === 'first'
      ? <><button type="button" className={primary} onClick={props.onDownloadAgain}>Download the voice again</button><button type="button" className={desktop.textButton} onClick={props.onRetryEngine}>Try again</button></>
      : <><button type="button" className={primary} onClick={props.onRetryEngine}>Try again</button>{downloadHelps(props.status.engineTrouble) === 'maybe' && <button type="button" className={desktop.textButton} onClick={props.onDownloadAgain}>Download the voice again</button>}</>,
  }),
  ready: (props) => ({
    heading: 'The voice is ready',
    main: <><ActiveModel status={props.status} /><DefaultVoiceSample isStarting={false} /></>,
    actions: <><button type="button" className={primary} onClick={props.onOpenPdf}>Open a PDF…</button><button type="button" className={controls.button} onClick={props.onGoToLibrary}>Go to library</button></>,
  }),
};

/** UX1-A: one centred column that changes in place from the choice through the download to the ready sample. */
export const ModelSetup = (props: ModelSetupProps) => {
  const { transfer } = props.status;
  const parts = transfer.kind === 'none' ? PHASE_PARTS[installPhase(props.status)](props) : transferParts(props, transfer);
  return (
    <section className={styles.setup} aria-label="Voice setup" aria-busy={isTransferBusy(props.status)}>
      {parts.heading && <h2 className={styles.heading}>{parts.heading}</h2>}
      {parts.main}
      {parts.actions && <div className={styles.column}>{parts.actions}</div>}
    </section>
  );
};

/** The first-run screen: the library header over the setup column. */
export const FirstRunPage = (props: ModelSetupProps) => {
  const { onGoToLibrary } = props;
  const needsWayBack = setupNeedsWayBack(props.status);

  useEscapeKey(onGoToLibrary, needsWayBack);

  return (
    <PlayerRoom className={styles.page}>
      <LibraryHeader actions={needsWayBack ? <button type="button" className={controls.button} onClick={onGoToLibrary}>Back to library</button> : undefined} />
      <ModelSetup {...props} />
    </PlayerRoom>
  );
};
