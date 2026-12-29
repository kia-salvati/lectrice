import { useCallback, useEffect, useState } from 'react';
import { AddedMessage } from '../components/AddedNews/AddedMessage';
import { DropLayer } from '../components/DropLayer/DropLayer';
import type { Route } from '../config/routes';
import { useIsWritingNote } from '../hooks/leftNotes';
import type { AddOptions, ImportSource, Opening } from '../hooks/importQueue';
import { useIsAsked } from '../hooks/openDialogs';
import { pdfFileSource } from '../hooks/pdfFileSource';
import { useHashRoute } from '../hooks/useHashRoute';
import { useImportQueue } from '../hooks/useImportQueue';
import { usePdfChooser } from '../hooks/usePdfChooser';
import { LibraryPage } from '../pages/LibraryPage/LibraryPage';
import { ReaderPage } from '../pages/ReaderPage/ReaderPage';
import type { ReaderShell } from '../pages/ReaderPage/readerShell';
import { readBookAgain } from '../player/bringBackHeardBook';
import { cannotSpeak, voiceThatReads } from '../player/cannotSpeak';
import { HeardBook } from '../player/HeardBook';
import { NewsInDialog } from '../player/NewsInDialog';
import { booksAtHand, dismissWaiting, goOnWithVoice, isAnotherHeard, renameBook, stopHearing, useIsBeingRead, useIsBookBeingRead, useIsListening } from '../player/playerStore';
import { SmallPlayerOnScreen } from '../player/SmallPlayerOnScreen';
import { useSpeech } from '../player/useSpeech';
import type { DocumentId, ReadingProgress } from '../types/document';
import { documentTitle } from '../utils/documentTitle';
import type { AppInfo, DesktopCommands, Licenses, LinkId, ModelStatus } from './commands/types';
import { AudiobookDialog } from './components/AudiobookDialog/AudiobookDialog';
import { RemoveBookDialog } from './components/BookRemoval/RemoveBookDialog';
import { FirstRunPage } from './components/ModelSetup/ModelSetup';
import { NoVoiceDialog } from './components/NoVoiceDialog/NoVoiceDialog';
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
import { useNoVoiceDialog } from './hooks/useNoVoiceDialog';
import { useModelSetup } from './hooks/useModelSetup';
import { useOpenedFiles } from './hooks/useOpenedFiles';
import { usePhoneHelper } from './hooks/usePhoneHelper';
import { useWaitingBooks } from './hooks/useWaitingBooks';
import { useWindowClosing } from './hooks/useWindowClosing';
import { useWindowTheme } from './hooks/useWindowTheme';
import { openedFileSources } from './openedFileSource';
import { noVoiceText } from './utils/engineText';
import { isTransferBusy } from './utils/modelSetup';
import { modelTitle } from './utils/modelName';
import { makingPhones } from './utils/phoneHelper';
import { NO_OPEN_PANELS, toastPlacement } from '../utils/toastPlacement';
import { hasNoVoice, voiceStatusText } from './utils/voiceStatus';

/** UX1-A: the setup screen opens at start while there's no voice to load, unless "Not now" was chosen. One that can't be loaded has a window of its own. */
const needsSetup = (status: ModelStatus): boolean => (hasNoVoice(status) ? !status.setupDismissed : status.engine === 'missing');

/** Another one: health and voices are asked for again. While a model is loaded the answer waits, and the reading goes on with what is ready. */
const engineKey = (status: ModelStatus): string => `${status.engine}:${status.bundles.find((bundle) => bundle.active)?.id ?? ''}`;

/** The desktop app: the web app's library and reader, with the voice-model setup, settings, desktop export and toasts. */
export const DesktopApp = ({ commands }: { commands: DesktopCommands }) => {
  const { route, navigate } = useHashRoute();
  const commandErrors = useCommandErrors();
  const setup = useModelSetup(commands, commandErrors.report);
  const { status } = setup;
  const saves = useExportSaves(commands);
  const toasts = useExportToasts(commands);
  const exporter = useExportAvailability(commands);
  const awake = useExportAwake(commands);
  useWindowTheme(commands);
  useWindowClosing(commands);
  const isListening = useIsListening();
  useListeningState(commands, isListening);
  const isBeingRead = useIsBeingRead();
  const phone = usePhoneHelper(commands, commandErrors.report);
  const removal = useBookRemoval(commands, commandErrors.report, stopHearing);
  const isAskedAboutReadBook = useIsBookBeingRead(removal.asking?.documentId ?? null);
  const [setupOpen, setSetupOpen] = useState<boolean | null>(null);
  const [settingsTab, setSettingsTab] = useState<SettingsTab | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [licenses, setLicenses] = useState<Licenses | null>(null);
  const [openPanels, setOpenPanels] = useState(NO_OPEN_PANELS);
  /** The book whose reader should open with the popover on its export section. */
  const [openAtExportFor, setOpenAtExportFor] = useState<DocumentId | null>(null);
  /** Made from the library: the book is neither opened nor heard for it. */
  const [audiobook, setAudiobook] = useState<{ documentId: DocumentId; title: string; length: ReadingProgress | null } | null>(null);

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
  const voiceBundleId = status === null ? null : status.engineBundleId ?? status.bundles.find((bundle) => bundle.active)?.id ?? null;
  const speech = useSpeech(currentEngine, voiceBundleId === null ? null : () => setup.activate(voiceBundleId));
  const isVoiceLoading = speech.engine.isLoading || status?.engine === 'loading';
  const noVoice = useNoVoiceDialog(status?.engine ?? null, status?.engineTrouble ?? null, speech.engine.isLoading);
  const tryVoiceAgain = () => {
    if (!goOnWithVoice()) speech.engine.bring?.();
  };
  const settled = status !== null && status.engine !== 'loading';
  const { wake } = toasts;
  useEffect(() => {
    if (settled) wake();
  }, [currentEngine, settled, wake]);

  const openSettings = useCallback(() => setSettingsTab('reading'), []);
  const openPhoneSettings = useCallback(() => setSettingsTab('phone'), []);
  const openKeys = useCallback(() => setSettingsTab('keys'), []);
  const clearOpenAtExport = useCallback(() => setOpenAtExportFor(null), []);

  const isLibraryShown = setupOpen === false && route.name === 'library';
  const imports = useImportQueue({
    isLibraryShown,
    isInSettings: settingsOpen,
    isBeingRead,
    onOpenBook: (documentId) => navigate({ name: 'reader', documentId }),
    onShowBook: (documentId) => {
      setSettingsTab(null);
      setSetupOpen(false);
      navigate({ name: 'reader', documentId });
    },
    bookOnScreen: setupOpen === false && route.name === 'reader' ? route.documentId : null,
    onBookAdded: (documentId) => {
      removal.cameBack(documentId);
      readBookAgain(documentId);
    },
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
    openBooks: () => [...booksAtHand()],
    report: commandErrors.report,
    onBooksChanged: () => {
      // Its place may be another one now.
      dismissWaiting();
      setBooksVersion((version) => version + 1);
      readNamesAgain();
    },
  });

  const { added, dismissAdded } = imports;
  const isAddedRemoved = added !== null && removal.removed.some(({ documentId }) => documentId === added.documentId);
  useEffect(() => {
    if (isAddedRemoved) dismissAdded(added.id);
  }, [isAddedRemoved, added, dismissAdded]);

  const isAsked = useIsAsked();
  const isWritingNote = useIsWritingNote();
  const waitingBooks = useWaitingBooks(commands, booksVersion + imports.libraryVersion);

  useOpenedFiles(commands, ({ files, leftOut }) => {
    const sources = openedFileSources(commands, files);
    const isSingle = files.length === 1 && leftOut === 0;
    const opens = isSingle ? 'atOnce' : undefined;
    const isStart = setupOpen === null;
    const isQueued = imports.state.phase === 'importing';
    // Several take nobody away from anything, a message tells about them; at the start there is nothing yet to be taken from. A single one waits for its turn, and for whoever is asked or writes.
    if (files.length === 0 || (!isStart && (!isSingle || isQueued)) || (isSingle && (isAsked || isWritingNote))) {
      imports.add(sources, { leftOutBefore: leftOut, opens });
      return;
    }
    // Cancelled, everything is as it was: the book, the setup screen, or (null) whatever the start decides.
    imports.add(sources, {
      onNothingAdded: () => {
        setSetupOpen(setupOpen);
        navigate(route);
      },
      leftOutBefore: leftOut,
      opens,
    });
    setSettingsTab(null);
    setSetupOpen(false);
    navigate({ name: 'library' });
  });

  /** Dropped, or picked in the file window, on whatever screen. With every one of them cancelled the setup screen is back. */
  const addSources = (sources: ImportSource[], options: Pick<AddOptions, 'opens' | 'leftOutBefore'> = {}) => {
    if (!setupOpen) {
      imports.add(sources, options);
      return;
    }
    imports.add(sources, { ...options, opens: undefined, onNothingAdded: () => setSetupOpen(true) });
    setSetupOpen(false);
    navigate({ name: 'library' });
  };
  const addFiles = (files: File[], opens?: Opening) => addSources(files.map(pdfFileSource), { opens });
  /** The shell heard of the same drop, and has the files. */
  const addWithheldFiles = () => {
    commands.takeDroppedFiles().then(({ files, leftOut }) => {
      if (files.length > 0 || leftOut > 0) addSources(openedFileSources(commands, files), { leftOutBefore: leftOut });
    }).catch((cause: unknown) => console.error('Dropped files could not be taken', cause));
  };
  // Not the library's own: this one is there on every screen, and opens right from the key.
  const chooser = usePdfChooser((files) => {
    setSettingsTab(null);
    addFiles(files, 'whenQuiet');
  });
  useAppShortcuts({
    onOpenSettings: openSettings,
    onShowKeys: openKeys,
    onOpenPdf: () => {
      if (!isAsked) chooser.open();
    },
  });

  if (status === null || currentEngine === null) return <StartupState failed={setup.loadFailed} onRetry={setup.retryLoad} />;

  const activeBundle = status.bundles.find((bundle) => bundle.active) ?? null;
  const goTo = (target: Route) => {
    setSetupOpen(false);
    navigate(target);
  };
  const goToLibrary = () => goTo({ name: 'library' });
  const openBook = (documentId: DocumentId) => goTo({ name: 'reader', documentId });
  const openSetup = () => setSetupOpen(true);
  const openLink = (link: LinkId) => {
    commands.openLink(link).catch(commandErrors.report('open_link', "Couldn't open the link"));
  };
  const making = makingPhones(phone.status);

  const exportPanel: ReaderShell['renderExportPanel'] = (context) => <DesktopReaderExport context={context} status={status} saves={saves} exporter={exporter} awake={awake} onExportActive={wake} />;
  const readerShell: ReaderShell = {
    renderExportPanel: exportPanel,
    noVoiceNotice: hasNoVoice(status) ? <NoVoiceRow onGetVoice={openSetup} /> : null,
    voiceModelName: activeBundle && modelTitle(activeBundle),
    openSettings,
    panelNotice: making.length > 0 ? <PhoneMakingLine making={making} onOpen={openPhoneSettings} /> : null,
    voiceStatus: voiceStatusText(status),
    voiceProblem: status.engine === 'failed' ? noVoiceText(status.engineTrouble) : 'The voice stopped.',
    onTryVoiceAgain: tryVoiceAgain,
    booksVersion,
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
          onOpenPdf={chooser.open}
          onRetryEngine={tryVoiceAgain}
          onDownloadAgain={() => activeBundle && setup.download(activeBundle.id)}
          onOpenLink={openLink}
        />
      );
    }
    if (route.name === 'reader') {
      return <ReaderPage key={route.documentId} documentId={route.documentId} speech={speech} onBack={() => {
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
        onVoiceMissing={cannotSpeak(speech.engine) ? openSetup : null}
        onMakeAudiobook={(book) => setAudiobook({ documentId: book.id, title: documentTitle(book), length: book.lastSentenceId === null ? book.reading : null })}
        onRemoveBook={removal.ask}
        onBookRenamed={(book) => {
          renameBook(book.id, documentTitle(book));
          readNamesAgain();
        }}
        listVersion={removal.listVersion + booksVersion}
        waitingBooks={waitingBooks}
      />
    );
  };

  const closeSettings = () => setSettingsTab(null);
  const leaveSettings = <Args extends unknown[]>(go: (...args: Args) => void) => (...args: Args) => {
    closeSettings();
    go(...args);
  };
  const playerInSettings = (
    <>
      <SmallPlayerOnScreen isInSettings isLibrary={isLibraryShown} onOpenBook={leaveSettings(openBook)} onLibrary={leaveSettings(goToLibrary)} />
      <NewsInDialog>{added && <AddedMessage key={added.id} news={added} onOpen={leaveSettings(openBook)} onDismiss={dismissAdded} />}</NewsInDialog>
    </>
  );

  return (
    <>
      <HeardBook speech={speech} namesVersion={booksVersion} />
      {page()}
      <SmallPlayerOnScreen isLibrary={isLibraryShown} onOpenBook={openBook} onLibrary={goToLibrary} />
      {chooser.input}
      <DropLayer isInBook={!setupOpen && !settingsOpen && route.name === 'reader'} onFiles={addFiles} onWithheld={addWithheldFiles} />
      {settingsTab !== null && <DesktopSettings initialTab={settingsTab} status={status} voiceId={voiceThatReads(speech)} setup={setup} onTryVoiceAgain={tryVoiceAgain} phone={phone} backup={backup} waitingBooks={waitingBooks} info={info} licenses={licenses} onOpenLink={openLink} onClose={closeSettings} player={playerInSettings} />}
      {removal.asking && <RemoveBookDialog key={removal.asking.documentId} title={removal.asking.title} facts={removal.asking.facts} stopsVoice={isAskedAboutReadBook} onKeep={removal.keep} onRemove={removal.remove} />}
      {audiobook !== null && (
        <AudiobookDialog key={audiobook.documentId} documentId={audiobook.documentId} title={audiobook.title} length={audiobook.length} speech={speech} onClose={() => setAudiobook(null)}>{exportPanel}</AudiobookDialog>
      )}
      {/* The setup screen says the same in its place; whoever writes a note is told afterwards. */}
      {noVoice.isOpen && !setupOpen && !isWritingNote && (
        <NoVoiceDialog
          trouble={noVoice.trouble}
          isTrying={isVoiceLoading}
          onTryAgain={tryVoiceAgain}
          onDownload={voiceBundleId === null || isTransferBusy(status) ? null : () => {
            setup.download(voiceBundleId);
            noVoice.close();
            closeSettings();
            openSetup();
          }}
          onClose={noVoice.close}
        />
      )}
      <DesktopCornerCard
        commandErrors={commandErrors}
        removal={removal}
        toasts={toasts}
        saves={saves}
        phone={phone}
        imports={imports}
        placement={isWritingNote ? 'top' : toastPlacement(openPanels)}
        bookInPanel={audiobook?.documentId ?? (openPanels.panelOpen && route.name === 'reader' ? route.documentId : null)}
        onShowLibrary={goToLibrary}
        onOpenExport={({ documentId, title }) => {
          // Its panel is in the player of its page, which is the other book's.
          if (isAnotherHeard(documentId)) {
            setAudiobook({ documentId, title, length: null });
            return;
          }
          setOpenAtExportFor(documentId);
          openBook(documentId);
        }}
        onDownloadVoice={setup.download}
        onOpenAdded={openBook}
        isUnderSettings={settingsOpen}
      />
    </>
  );
};
