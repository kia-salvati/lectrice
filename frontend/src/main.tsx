import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { ErrorBoundary } from './components/ErrorBoundary/ErrorBoundary';
import { startAppearance } from './hooks/appearance';
import { startLeftNotes } from './hooks/leftNotes';
import './styles/tokens.css';
import './styles/global.css';

startAppearance();
startLeftNotes();

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </StrictMode>,
);
