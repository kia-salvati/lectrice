import { useEffect, useRef } from 'react';
import { shortcutFor } from '../config/shortcuts';
import type { ReaderAction, ShortcutAction } from '../config/shortcuts';
import { focusMovedByKeyboard, startedInside } from '../utils/events';
import { letterKeysSetting } from './settings';

/** What each key does. `goBack` answers false when there is nowhere to go back to: a browser then goes to the page before, as always. */
export type ReaderShortcuts = Record<Exclude<ReaderAction, 'goBack'>, () => void> & { goBack: () => boolean };

const isReaderAction = (action: ShortcutAction | null, shortcuts: ReaderShortcuts): action is ReaderAction => action !== null && action in shortcuts;

/** Fields one types in; a checkbox or a slider in the ⋯ panel has no use for Ctrl + F or Alt + ←. */
const TEXT_FIELDS = 'textarea, input:not([type="checkbox"], [type="radio"], [type="range"])';
/** These work from everywhere in the reader but a text field. */
const EVERYWHERE: ReadonlySet<ReaderAction> = new Set(['find', 'goBack']);

/**
 * The reader's keys (`config/shortcuts.ts`). Ignored inside form fields, inside anything marked `data-own-keys` (the
 * chapters panels drive their own keys), and while a modal dialog (settings, a question) covers the reader. Space presses
 * a button only when it was reached with Tab: after a click on one (or on ⋯, whose panel gives the focus back) it plays or pauses.
 */
export const useReaderShortcuts = (shortcuts: ReaderShortcuts): void => {
  const shortcutsRef = useRef(shortcuts);
  useEffect(() => {
    shortcutsRef.current = shortcuts;
  });

  useEffect(() => {
    let focusedByKeyboard = false;
    const trackFocus = (event: KeyboardEvent | PointerEvent) => {
      focusedByKeyboard = focusMovedByKeyboard(focusedByKeyboard, event);
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      const action = shortcutFor(event, letterKeysSetting.get() === 'on');
      if (!isReaderAction(action, shortcutsRef.current) || document.querySelector('dialog:modal')) return;
      const target = event.target instanceof HTMLElement ? event.target : null;
      if (target?.matches(EVERYWHERE.has(action) ? TEXT_FIELDS : 'input, select, textarea')) return;
      if (!EVERYWHERE.has(action) && startedInside(event, '[data-own-keys]')) return;
      // Shift and an arrow first of all make a selection longer.
      if (event.shiftKey && event.key.startsWith('Arrow') && window.getSelection()?.isCollapsed === false) return;
      if (action === 'togglePlay' && target?.matches('button, a, summary')) {
        if (focusedByKeyboard) return;
        // Without the focus it can't also be pressed when the key goes up.
        target.blur();
      }
      if (shortcutsRef.current[action]() !== false) event.preventDefault();
    };
    // Captured, so a handler that stops the event can't hide it.
    window.addEventListener('keydown', trackFocus, true);
    window.addEventListener('pointerdown', trackFocus, true);
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('keydown', trackFocus, true);
      window.removeEventListener('pointerdown', trackFocus, true);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, []);
};
