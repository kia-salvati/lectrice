import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import styles from './Menu.module.css';

export interface MenuItem {
  label: string;
  icon?: React.ReactNode;
  /** In the error look: it takes something away. */
  danger?: boolean;
  onPick: () => void;
}

interface MenuProps {
  /** What the button shows. */
  children: React.ReactNode;
  buttonClass: string;
  /** For a button that shows only a sign. */
  buttonLabel?: string;
  title?: string;
  disabled?: boolean;
  items: readonly MenuItem[];
  /** Which edge the menu shares with the button. */
  align?: 'left' | 'right';
}

const MENU_GAP_PX = 4;

interface MenuPlace { top: number; left: number; }

/** Under the button; above it when the window has no room below. */
const placeUnder = (button: HTMLElement, menu: HTMLElement, align: 'left' | 'right'): MenuPlace => {
  const rect = button.getBoundingClientRect();
  const roomBelow = window.innerHeight - rect.bottom - MENU_GAP_PX;
  const top = menu.offsetHeight <= roomBelow ? rect.bottom + MENU_GAP_PX : rect.top - MENU_GAP_PX - menu.offsetHeight;
  return { top, left: align === 'left' ? rect.left : Math.max(MENU_GAP_PX, rect.right - menu.offsetWidth) };
};

/** Where keyboard focus goes next in the menu, wrapping at both ends. */
const nextIndex = (items: readonly HTMLElement[], key: string): number | null => {
  const active = document.activeElement;
  const at = active instanceof HTMLElement ? items.indexOf(active) : -1;
  switch (key) {
    case 'ArrowDown': return (at + 1) % items.length;
    case 'ArrowUp': return (at - 1 + items.length) % items.length;
    case 'Home': return 0;
    case 'End': return items.length - 1;
    default: return null;
  }
};

/**
 * A button with a menu. Enter, Space or ↓ open it and focus the first item; ↑/↓ move; Escape closes and returns to the
 * button; Tab, scrolling or a click elsewhere closes. The menu is fixed so a dialog's clipping never cuts it off.
 */
export const Menu = ({ children, buttonClass, buttonLabel, title, disabled = false, items, align = 'left' }: MenuProps) => {
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState<MenuPlace | null>(null);
  const wrapRef = useRef<HTMLSpanElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const buttonId = useId();

  const close = (focusButton: boolean) => {
    setOpen(false);
    setPlace(null);
    if (focusButton) buttonRef.current?.focus();
  };

  useLayoutEffect(() => {
    const button = buttonRef.current;
    const menu = menuRef.current;
    if (!open || !button || !menu) return;
    setPlace(placeUnder(button, menu, align));
    menu.querySelector<HTMLElement>('[role="menuitem"]')?.focus({ preventScroll: true });
  }, [open, align]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!(event.target instanceof Node) || !wrapRef.current?.contains(event.target)) close(false);
    };
    const onScroll = () => close(false);
    document.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      document.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('scroll', onScroll);
    };
  }, [open]);

  const onButtonKeyDown = (event: React.KeyboardEvent) => {
    if (event.key !== 'ArrowDown' || open) return;
    event.preventDefault();
    setOpen(true);
  };

  const onMenuKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === 'Escape') {
      // Also keeps a surrounding <dialog> from taking the key as its own cancel.
      event.preventDefault();
      event.stopPropagation();
      close(true);
      return;
    }
    if (event.key === 'Tab') {
      // Focus goes back to the button first, so the Tab moves on from there instead of from a removed item.
      close(true);
      return;
    }
    const entries = Array.from(menuRef.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? []);
    const index = nextIndex(entries, event.key);
    if (index === null) return;
    event.preventDefault();
    // A list around the button may move by the same keys.
    event.stopPropagation();
    entries[index]?.focus();
  };

  const pick = (item: MenuItem) => {
    close(true);
    item.onPick();
  };

  return (
    <span ref={wrapRef} className={styles.wrap}>
      <button ref={buttonRef} id={buttonId} type="button" className={buttonClass} aria-label={buttonLabel} title={title} disabled={disabled} aria-haspopup="menu" aria-expanded={open} onClick={() => (open ? close(false) : setOpen(true))} onKeyDown={onButtonKeyDown}>{children}</button>
      {open && (
        <div ref={menuRef} className={styles.menu} role="menu" aria-labelledby={buttonId} style={place ?? undefined} onKeyDown={onMenuKeyDown}>
          {items.map((item) => (
            <button key={item.label} type="button" role="menuitem" tabIndex={-1} className={item.danger ? `${styles.item} ${styles.danger}` : styles.item} onClick={() => pick(item)}>{item.icon}{item.label}</button>
          ))}
        </div>
      )}
    </span>
  );
};
