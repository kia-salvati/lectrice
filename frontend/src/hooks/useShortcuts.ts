import { useEffect, useRef } from 'react';
import { shortcutFor } from '../config/shortcuts';
import type { ReaderAction, ShortcutAction } from '../config/shortcuts';
import { focusMovedByKeyboard, startedInside } from '../utils/events';
import { letterKeysSetting } from './settings';

/** What each key does. False: there is nothing to do, and the key does what it does in any page (Space scrolls, Alt + ← goes to the page before). */
export type Shortcuts = Partial<Record<ReaderAction, () => boolean | void>>;

const isWanted = (action: ShortcutAction | null, shortcuts: Shortcuts): action is ReaderAction => action !== null && action in shortcuts;

/** Fields one types in; a checkbox or a slider in the ⋯ panel has no use for Ctrl + F or Alt + ←. */
const TEXT_FIELDS = 'textarea, input:not([type="checkbox"], [type="radio"], [type="range"])';
/** These work from everywhere in the reader but a text field. */
const EVERYWHERE: ReadonlySet<ReaderAction> = new Set(['find', 'goBack']);

/** Under an open dialog the keys rest. Only the settings let Space through (`ModalDialog`'s `letsPlay`). */
const isUnderDialog = (action: ReaderAction): boolean => [...document.querySelectorAll('dialog:modal')].some((dialog) => action !== 'togglePlay' || !dialog.matches('[data-player-keys]'));

/**
 * The keys of the reader and the player (`config/shortcuts.ts`). Ignored inside form fields, inside menus and anything marked
 * `data-own-keys` (the chapters panels drive their own keys), and while a modal dialog covers the page. Space presses
 * a button only when it was reached with Tab: after a click on one (or on ⋯, whose panel gives the focus back) it plays or pauses.
 */
export const useShortcuts = (shortcuts: Shortcuts): void => {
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
      if (!isWanted(action, shortcutsRef.current) || isUnderDialog(action)) return;
      const target = event.target instanceof HTMLElement ? event.target : null;
      if (target?.matches(EVERYWHERE.has(action) ? TEXT_FIELDS : 'input, select, textarea')) return;
      if (!EVERYWHERE.has(action) && startedInside(event, '[data-own-keys], [role="menu"]')) return;
      // Shift and an arrow first of all make a selection longer.
      if (event.shiftKey && event.key.startsWith('Arrow') && window.getSelection()?.isCollapsed === false) return;
      const isOnButton = action === 'togglePlay' && target?.matches('button, a, summary') === true;
      if (isOnButton && focusedByKeyboard) return;
      if (shortcutsRef.current[action]?.() === false) return;
      event.preventDefault();
      // Without the focus it can't also be pressed when the key goes up.
      if (isOnButton) target.blur();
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
