import { Suspense, lazy, useEffect, useState } from 'react';
import { AnnouncerProvider } from './components/Announcer/Announcer';
import { ImportCard } from './components/ImportCard/ImportCard';
import { useHashRoute } from './hooks/useHashRoute';
import { useImportQueue } from './hooks/useImportQueue';
import { LibraryPage } from './pages/LibraryPage/LibraryPage';
import { ReaderPage } from './pages/ReaderPage/ReaderPage';
import { platform } from './platform';
import { NO_OPEN_PANELS, toastPlacement } from './utils/toastPlacement';

const desktopShell = platform.desktop;
/** Fetched only in the desktop build: the web build has no shell, so it never loads the desktop code. */
const DesktopApp = desktopShell && lazy(() => desktopShell.loadUi().then((ui) => ({ default: ui.DesktopApp })));

const WebApp = () => {
  const { route, navigate } = useHashRoute();
  const [openPanels, setOpenPanels] = useState(NO_OPEN_PANELS);
  const imports = useImportQueue({ isLibraryShown: route.name === 'library', onOpenBook: (documentId) => navigate({ name: 'reader', documentId }) });
  const goToLibrary = () => navigate({ name: 'library' });
  return (
    <>
      {route.name === 'reader'
        ? <ReaderPage key={route.documentId} documentId={route.documentId} onBack={goToLibrary} onOpenPanelsChange={setOpenPanels} />
        : <LibraryPage imports={imports} />}
      {imports.card && <ImportCard state={imports.card} placement={toastPlacement(openPanels)} onShow={goToLibrary} onDismiss={imports.dismissCard} />}
    </>
  );
};

export const App = () => {
  // A file dropped outside the drop zone must not make the browser navigate to the PDF.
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
