import { useCallback, useEffect, useRef, useState } from 'react';
import type { Route } from '../config/routes';
import { useAfterFileDialog } from '../hooks/useAfterFileDialog';
import { useHashRoute } from '../hooks/useHashRoute';
import { useImportQueue } from '../hooks/useImportQueue';
import { LibraryPage } from '../pages/LibraryPage/LibraryPage';
import { ReaderPage } from '../pages/ReaderPage/ReaderPage';
import type { ReaderShell } from '../pages/ReaderPage/readerShell';
import type { DocumentId } from '../types/document';
import type { AppInfo, DesktopCommands, Licenses, LinkId, ModelStatus } from './commands/types';
import { RemoveBookDialog } from './components/BookRemoval/RemoveBookDialog';
import { FirstRunPage } from './components/ModelSetup/ModelSetup';
import { NoVoiceRow } from './components/NoVoiceRow/NoVoiceRow';
import { PhoneChip, PhoneMakingLine } from './components/PhoneChip/PhoneChip';
import { SettingsButton } from './components/SettingsDialog/SettingsButton';
import type { SettingsTab } from './components/SettingsDialog/SettingsDialog';
import { StartupState } from './components/StartupState/StartupState';
import { VoiceStrip } from './components/VoiceStrip/VoiceStrip';
import { DesktopCornerCard } from './DesktopCornerCard';
import { DesktopReaderExport } from './DesktopReaderExport';
import { DesktopSettings } from './DesktopSettings';
import { useAppShortcuts } from './hooks/useAppShortcuts';
import { useBackup } from './hooks/useBackup';
import { useBookRemoval } from './hooks/useBookRemoval';
import { useExportAvailability } from './hooks/useExportAvailability';
import { useExportAwake } from './hooks/useExportAwake';
import { useExportSaves } from './hooks/useExportSaves';
import { useCommandErrors } from './hooks/useCommandErrors';
import { useExportToasts } from './hooks/useExportToasts';
import { useListeningState } from './hooks/useListeningState';
import { useModelSetup } from './hooks/useModelSetup';
import { useOpenedFiles } from './hooks/useOpenedFiles';
import { usePhoneHelper } from './hooks/usePhoneHelper';
import { useVoiceSample } from './hooks/useVoiceSample';
import { useWaitingBooks } from './hooks/useWaitingBooks';
import { useWindowClosing } from './hooks/useWindowClosing';
import { useWindowTheme } from './hooks/useWindowTheme';
import { openedFileSources } from './openedFileSource';
import { modelTitle } from './utils/modelName';
import { makingPhones } from './utils/phoneHelper';
import { NO_OPEN_PANELS, toastPlacement } from '../utils/toastPlacement';
import { hasNoVoice, voiceStatusText } from './utils/voiceStatus';

/** UX1-A: the setup screen opens at start while there's no working voice, unless "Not now" was chosen with none installed. */
const needsSetup = (status: ModelStatus): boolean => status.engine !== 'ready' && status.engine !== 'loading' && !(status.setupDismissed && hasNoVoice(status));

/** The engine the reader was opened with: a reader opened before the voice was ready asks for health and voices again. */
const engineKey = (status: ModelStatus): string => `${status.engine}:${status.bundles.find((bundle) => bundle.active)?.id ?? ''}`;

/** The desktop app: the web app's library and reader, with the voice-model setup, settings, desktop export and toasts. */
export const DesktopApp = ({ commands }: { commands: DesktopCommands }) => {
  const { route, navigate } = useHashRoute();
  const commandErrors = useCommandErrors();
  const setup = useModelSetup(commands, commandErrors.report);
  const { status } = setup;
  const sample = useVoiceSample(status?.engine === 'ready');
  const saves = useExportSaves(commands);
  const toasts = useExportToasts(commands);
  const exporter = useExportAvailability(commands);
  const awake = useExportAwake(commands);
  useWindowTheme(commands);
  useWindowClosing(commands);
  const [isListening, setIsListening] = useState(false);
  useListeningState(commands, isListening);
  const phone = usePhoneHelper(commands, commandErrors.report);
  const removal = useBookRemoval(commands, commandErrors.report);
  const [setupOpen, setSetupOpen] = useState<boolean | null>(null);
  const [settingsTab, setSettingsTab] = useState<SettingsTab | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [licenses, setLicenses] = useState<Licenses | null>(null);
  const [openPanels, setOpenPanels] = useState(NO_OPEN_PANELS);
  /** The book whose reader should open with the popover on its export section. */
  const [openAtExportFor, setOpenAtExportFor] = useState<DocumentId | null>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const afterFileDialog = useAfterFileDialog();

  // Decided once, on the first status; afterwards only the user opens and closes it.
  if (status !== null && setupOpen === null) setSetupOpen(needsSetup(status));

  useEffect(() => {
    commands.appInfo().then(setInfo).catch((cause: unknown) => console.error('App info failed', cause));
  }, [commands]);

  // The license texts are read the first time the settings open.
  const settingsOpen = settingsTab !== null;
  useEffect(() => {
    if (!settingsOpen || licenses !== null) return;
    commands.licenses().then(setLicenses).catch((cause: unknown) => console.error('Licenses failed', cause));
  }, [commands, settingsOpen, licenses]);

  // Exports continue after an engine reload, so the toast looks again once the engine has settled (the shell can't
  // list exports while it swaps the engine).
  const currentEngine = status === null ? null : engineKey(status);
  const settled = status !== null && status.engine !== 'loading';
  const { wake } = toasts;
  useEffect(() => {
    if (settled) wake();
  }, [currentEngine, settled, wake]);

  const openSettings = useCallback(() => setSettingsTab('reading'), []);
  const openPhoneSettings = useCallback(() => setSettingsTab('phone'), []);
  const openKeys = useCallback(() => setSettingsTab('keys'), []);
  useAppShortcuts({ onOpenSettings: openSettings, onShowKeys: openKeys });
  const clearOpenAtExport = useCallback(() => setOpenAtExportFor(null), []);

  const imports = useImportQueue({
    isLibraryShown: setupOpen === false && route.name === 'library',
    onOpenBook: (documentId) => navigate({ name: 'reader', documentId }),
    onBookAdded: removal.cameBack,
  });

  /** Goes up when a backup was restored: the lists, names and bookmarks on the screen are read again. */
  const [booksVersion, setBooksVersion] = useState(0);
  const { retryLoad: readModelStatus } = setup;
  const readNamesAgain = useCallback(() => {
    // Both name books by what the shell last told: unfinished exports, and the model an export uses.
    wake();
    readModelStatus();
  }, [wake, readModelStatus]);
  const backup = useBackup({
    commands,
    openBook: setupOpen === false && route.name === 'reader' ? route.documentId : null,
    report: commandErrors.report,
    onBooksChanged: () => {
      setBooksVersion((version) => version + 1);
      readNamesAgain();
    },
  });

  const waitingBooks = useWaitingBooks(commands, booksVersion + imports.libraryVersion);

  useOpenedFiles(commands, ({ files, leftOut }) => {
    const sources = openedFileSources(commands, files);
    const isAlone = files.length === 1 && leftOut === 0 && imports.state.phase !== 'importing';
    // Several don't take a reader out of the book; a card tells about them there. Nor do files that were all left out.
    if (files.length === 0 || (!isAlone && setupOpen === false && route.name === 'reader')) {
      imports.add(sources, undefined, leftOut);
      return;
    }
    // Cancelled, everything is as it was: the book, the setup screen, or (null) whatever the start decides.
    imports.add(sources, () => {
      setSetupOpen(setupOpen);
      navigate(route);
    }, leftOut);
    setSettingsTab(null);
    setSetupOpen(false);
    navigate({ name: 'library' });
  });

  if (status === null || currentEngine === null) return <StartupState failed={setup.loadFailed} onRetry={setup.retryLoad} />;

  const activeBundle = status.bundles.find((bundle) => bundle.active) ?? null;
  const goTo = (target: Route) => {
    setSetupOpen(false);
    navigate(target);
  };
  const goToLibrary = () => goTo({ name: 'library' });
  const openSetup = () => setSetupOpen(true);
  const openLink = (link: LinkId) => {
    commands.openLink(link).catch(commandErrors.report('open_link', "Couldn't open the link"));
  };
  const making = makingPhones(phone.status);

  const readerShell: ReaderShell = {
    renderExportPanel: (context) => <DesktopReaderExport context={context} status={status} saves={saves} exporter={exporter} awake={awake} onExportActive={wake} />,
    noVoiceNotice: hasNoVoice(status) ? <NoVoiceRow onGetVoice={openSetup} /> : null,
    voiceModelName: activeBundle && modelTitle(activeBundle),
    openSettings,
    panelNotice: making.length > 0 ? <PhoneMakingLine making={making} onOpen={openPhoneSettings} /> : null,
    voiceStatus: voiceStatusText(status),
    booksVersion,
    onListeningChange: setIsListening,
    openAtExport: route.name === 'reader' && route.documentId === openAtExportFor,
    onOpenedAtExport: clearOpenAtExport,
  };

  const page = () => {
    if (setupOpen) {
      return (
        <FirstRunPage
          status={status}
          selectedBundleId={setup.selectedBundleId}
          onSelect={setup.select}
          onDownload={setup.download}
          onPause={setup.pause}
          onCancel={setup.cancel}
          onImport={setup.importModel}
          importKind={setup.importKind}
          onNotNow={() => {
            setup.dismissSetup();
            goToLibrary();
          }}
          onGoToLibrary={goToLibrary}
          onOpenPdf={() => fileInputRef.current?.click()}
          onRetryEngine={() => activeBundle && setup.activate(activeBundle.id)}
          onDownloadAgain={() => activeBundle && setup.download(activeBundle.id)}
          onOpenLink={openLink}
          voiceLabel={sample.voiceLabel}
          sample={sample.state}
          sampleFailed={sample.failed}
          onToggleSample={sample.toggle}
        />
      );
    }
    if (route.name === 'reader') {
      return <ReaderPage key={`${route.documentId}/${currentEngine}`} documentId={route.documentId} onBack={() => {
        clearOpenAtExport();
        navigate({ name: 'library' });
      }} onOpenPanelsChange={setOpenPanels} shell={readerShell} />;
    }
    const transfer = status.transfer;
    return (
      <LibraryPage
        imports={imports}
        headerActions={<><PhoneChip making={making} onOpen={openPhoneSettings} /><SettingsButton onOpen={openSettings} /></>}
        notice={<VoiceStrip status={status} onGetVoice={openSetup} onResume={() => transfer.kind === 'paused' && setup.download(transfer.bundleId)} onDetails={openSetup} onDismiss={setup.cancel} />}
        onRemoveBook={removal.ask}
        onBookRenamed={readNamesAgain}
        listVersion={removal.listVersion + booksVersion}
        waitingBooks={waitingBooks}
      />
    );
  };

  return (
    <>
      {page()}
      {/* The setup screen's "Open a PDF…" opens the chooser right from the click; once the dialog has closed, the library adds the files. With every one of them cancelled, it is back here. */}
      <input
        ref={fileInputRef}
        type="file"
        accept="application/pdf,.pdf"
        multiple
        hidden
        onChange={(event) => {
          const files = Array.from(event.target.files ?? []);
          event.target.value = '';
          if (files.length === 0) return;
          afterFileDialog(() => {
            imports.addFiles(files, openSetup);
            goToLibrary();
          });
        }}
      />
      {settingsTab !== null && <DesktopSettings initialTab={settingsTab} status={status} setup={setup} phone={phone} backup={backup} waitingBooks={waitingBooks} info={info} licenses={licenses} onOpenLink={openLink} onClose={() => setSettingsTab(null)} />}
      {removal.asking && <RemoveBookDialog key={removal.asking.documentId} title={removal.asking.title} facts={removal.asking.facts} onKeep={removal.keep} onRemove={removal.remove} />}
      <DesktopCornerCard
        commandErrors={commandErrors}
        removal={removal}
        toasts={toasts}
        saves={saves}
        phone={phone}
        imports={imports}
        placement={toastPlacement(openPanels)}
        bookInPanel={openPanels.panelOpen && route.name === 'reader' ? route.documentId : null}
        onShowLibrary={goToLibrary}
        onOpenBook={(documentId) => {
          setOpenAtExportFor(documentId);
          goTo({ name: 'reader', documentId });
        }}
        onDownloadVoice={setup.download}
      />
    </>
  );
};
