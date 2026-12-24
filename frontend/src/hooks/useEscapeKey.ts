import { useEffect } from 'react';

/** Runs `onEscape` on Escape anywhere on the page while `active`. An open menu or dialog takes the key for itself. */
export const useEscapeKey = (onEscape: () => void, active = true): void => {
  useEffect(() => {
    if (!active) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || document.querySelector('dialog:modal')) return;
      onEscape();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [onEscape, active]);
};
