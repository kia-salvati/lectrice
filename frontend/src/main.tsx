import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { ErrorBoundary } from './components/ErrorBoundary/ErrorBoundary';
import { startAppearance } from './hooks/appearance';
import { startLeftNotes } from './hooks/leftNotes';
import { platform } from './platform';
import { bringBackHeardBook } from './player/bringBackHeardBook';
import { whenVoiceHasRoom } from './player/voiceRoom';
import './styles/tokens.css';
import './styles/global.css';

startAppearance(whenVoiceHasRoom);
startLeftNotes();
bringBackHeardBook({ isInShell: platform.desktop !== null });

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </StrictMode>,
);
