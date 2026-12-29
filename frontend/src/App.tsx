import { Suspense, lazy, useEffect, useState } from 'react';
import { AddedCard } from './components/AddedNews/AddedCard';
import { AnnouncerProvider } from './components/Announcer/Announcer';
import { DropLayer } from './components/DropLayer/DropLayer';
import { ImportCard } from './components/ImportCard/ImportCard';
import { useHashRoute } from './hooks/useHashRoute';
import { useImportQueue } from './hooks/useImportQueue';
import { LibraryPage } from './pages/LibraryPage/LibraryPage';
import { ReaderPage } from './pages/ReaderPage/ReaderPage';
import { platform } from './platform';
import { readBookAgain } from './player/bringBackHeardBook';
import { cannotSpeak } from './player/cannotSpeak';
import { HeardBook } from './player/HeardBook';
import { renameBook, useIsBeingRead } from './player/playerStore';
import { SmallPlayerOnScreen } from './player/SmallPlayerOnScreen';
import { useSpeech } from './player/useSpeech';
import type { DocumentId } from './types/document';
import { documentTitle } from './utils/documentTitle';
import { NO_OPEN_PANELS, toastPlacement } from './utils/toastPlacement';

const desktopShell = platform.desktop;
/** Fetched only in the desktop build: the web build has no shell, so it never loads the desktop code. */
const DesktopApp = desktopShell && lazy(() => desktopShell.loadUi().then((ui) => ({ default: ui.DesktopApp })));

/** The server keeps one engine as long as it runs. */
const SERVER_ENGINE = 'server';

const WebApp = () => {
  const { route, navigate } = useHashRoute();
  const speech = useSpeech(SERVER_ENGINE);
  const [openPanels, setOpenPanels] = useState(NO_OPEN_PANELS);
  const openBook = (documentId: DocumentId) => navigate({ name: 'reader', documentId });
  const imports = useImportQueue({ isLibraryShown: route.name === 'library', isBeingRead: useIsBeingRead(), onOpenBook: openBook, bookOnScreen: route.name === 'reader' ? route.documentId : null, onBookAdded: readBookAgain });
  const goToLibrary = () => navigate({ name: 'library' });
  const card = () => {
    const placement = toastPlacement(openPanels);
    if (imports.card?.phase !== 'ended' && imports.added) return <AddedCard key={imports.added.id} news={imports.added} placement={placement} onOpen={openBook} onDismiss={imports.dismissAdded} />;
    return imports.card && <ImportCard state={imports.card} placement={placement} onShow={goToLibrary} onDismiss={imports.dismissCard} />;
  };
  return (
    <>
      <HeardBook speech={speech} />
      {route.name === 'reader'
        ? <ReaderPage key={route.documentId} documentId={route.documentId} speech={speech} onBack={goToLibrary} onOpenPanelsChange={setOpenPanels} />
        : <LibraryPage imports={imports} onVoiceMissing={cannotSpeak(speech.engine) ? openBook : null} onBookRenamed={(book) => renameBook(book.id, documentTitle(book))} />}
      <SmallPlayerOnScreen isLibrary={route.name === 'library'} onOpenBook={openBook} onLibrary={goToLibrary} />
      {card()}
      <DropLayer isInBook={route.name === 'reader'} onFiles={imports.addFiles} />
    </>
  );
};

export const App = () => {
  // `DropLayer` takes the files; the browser must never go to a dropped PDF itself.
  useEffect(() => {
    const prevent = (event: DragEvent) => event.preventDefault();
    window.addEventListener('dragover', prevent);
    window.addEventListener('drop', prevent);
    return () => {
      window.removeEventListener('dragover', prevent);
      window.removeEventListener('drop', prevent);
    };
  }, []);

  return (
    <AnnouncerProvider>
      {DesktopApp && desktopShell ? <Suspense fallback={null}><DesktopApp commands={desktopShell.commands} /></Suspense> : <WebApp />}
    </AnnouncerProvider>
  );
};
