import { useEffect, useRef } from 'react';
import { useAnnounce } from '../../components/Announcer/useAnnounce';
import { shortcutFor } from '../../config/shortcuts';
import type { ShortcutAction } from '../../config/shortcuts';
import { letterKeysSetting, textSizeSetting } from '../../hooks/settings';
import { DEFAULT_TEXT_SIZE, largerText, smallerText, textSizeText } from '../../utils/textSize';

interface AppShortcuts { onOpenSettings: () => void; onShowKeys: () => void; onOpenPdf: () => void; }

const SIZE_AFTER: Partial<Record<ShortcutAction, (px: number) => number>> = { largerText, smallerText, usualText: () => DEFAULT_TEXT_SIZE };

/** Alt with these means "previous page" and "next page" in some web views, which would leave the book. The app has no pages to leaf through. */
const HISTORY_KEYS: ReadonlySet<string> = new Set(['ArrowLeft', 'ArrowRight']);

/** Windows' web view has a find field of its own. It must not open beside Lectrice's, nor where there is nothing to find. */
const opensFindField = ({ key, ctrlKey, metaKey, altKey }: KeyboardEvent): boolean => key === 'F3' || ((ctrlKey || metaKey) && !altKey && ['f', 'g'].includes(key.toLowerCase()));

/** The keys that work on every screen of the desktop app: a PDF, settings, the list of keys, text size. */
export const useAppShortcuts = (shortcuts: AppShortcuts): void => {
  const announce = useAnnounce();
  const shortcutsRef = useRef(shortcuts);
  useEffect(() => {
    shortcutsRef.current = shortcuts;
  });

  useEffect(() => {
    const changeSize = (sizeAfter: (px: number) => number) => {
      const next = sizeAfter(textSizeSetting.get());
      textSizeSetting.set(next);
      announce(`Text size: ${textSizeText(next)}`);
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if ((event.altKey && HISTORY_KEYS.has(event.key)) || opensFindField(event)) event.preventDefault();
      const action = shortcutFor(event, letterKeysSetting.get() === 'on');
      if (action === null) return;
      const sizeAfter = SIZE_AFTER[action];
      if (sizeAfter) {
        // Under a viewer the change would only be seen later; the page viewer uses these keys for the page.
        if (document.querySelector('[data-covers-text]') === null) changeSize(sizeAfter);
      }
      else if (action === 'openSettings') shortcutsRef.current.onOpenSettings();
      else if (action === 'openPdf') shortcutsRef.current.onOpenPdf();
      else if (action === 'showKeys' && !isTypingOrAsked(event)) shortcutsRef.current.onShowKeys();
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [announce]);
};

/** "?" is also a sign one types, and no question should be covered by the settings. */
const isTypingOrAsked = (event: KeyboardEvent): boolean => (event.target instanceof Element && event.target.matches('input, select, textarea')) || document.querySelector('dialog:modal') !== null;
