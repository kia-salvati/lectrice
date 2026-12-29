import { useCallback, useEffect, useRef, useState } from 'react';
import { NARROW_SCREEN_QUERY, RAIL_OPEN_STORAGE_KEY, WIDE_SCREEN_QUERY } from '../config/constants';
import { readStored, writeStored } from '../utils/storage';
import { useMediaQuery } from './useMediaQuery';

/** A wish to have the focus, new with every `count` (0: none yet): in the field, or on the current chapter. */
export interface PanelFocusRequest { count: number; target: 'chapter' | 'field'; }

export interface ChaptersPanel {
  /** The rail is on screen: wide window, and the reader has not closed it, or has opened it in a book without chapters. */
  railShown: boolean;
  /** The rail could show (wide window, a book with chapters) but is closed: "Chapters" stands in the strip. */
  railClosed: boolean;
  isSheetOpen: boolean;
  /** Phones: the sheet is a modal. */
  isSheetModal: boolean;
  focusRequest: PanelFocusRequest;
  openRail: () => void;
  closeRail: () => void;
  /** The popover's "Chapters…": the rail when it shows, the sheet otherwise. */
  openChapters: () => void;
  /** Ctrl+F and the ⋯ panel's "Find": whichever panel fits the window, with the focus in its field. */
  openFind: () => void;
  /** The pill's chapters button. */
  toggleSheet: () => void;
  closeSheet: () => void;
  /** The C key: the rail where it is available, the sheet elsewhere. */
  toggleWithKey: () => void;
  /** Escape inside a panel: back to where the reader was. */
  returnFocus: () => void;
}

const readRailOpen = (): boolean => readStored(RAIL_OPEN_STORAGE_KEY) !== '0';

const writeRailOpen = (open: boolean): void => writeStored(RAIL_OPEN_STORAGE_KEY, open ? '1' : '0');

/** View state of the chapters rail and sheet: which one is open, where focus came from, and what the C key does. `onShowChapters`: opened for the chapters, so words that were looked for before must not stand in their place; `onFind`: they are wanted again. */
export const useChaptersPanel = (hasToc: boolean, { onShowChapters, onFind }: { onShowChapters: () => void; onFind: () => void }): ChaptersPanel => {
  const isWide = useMediaQuery(WIDE_SCREEN_QUERY);
  const isSheetModal = useMediaQuery(NARROW_SCREEN_QUERY);
  const [isRailOpen, setIsRailOpen] = useState(readRailOpen);
  const [isSheetOpen, setIsSheetOpen] = useState(false);
  /** Without chapters the rail is empty but for the field and bookmarks: it opens on request, and only for this visit. */
  const [isBareRailOpen, setIsBareRailOpen] = useState(false);
  const [focusRequest, setFocusRequest] = useState<PanelFocusRequest>({ count: 0, target: 'chapter' });
  const openerRef = useRef<HTMLElement | null>(null);

  useEffect(() => writeRailOpen(isRailOpen), [isRailOpen]);

  const setRail = hasToc ? setIsRailOpen : setIsBareRailOpen;
  const railShown = isWide && (hasToc ? isRailOpen : isBareRailOpen);
  const requestFocus = (target: PanelFocusRequest['target']) => {
    if (target === 'chapter') onShowChapters();
    else onFind();
    setFocusRequest(({ count }) => ({ count: count + 1, target }));
  };

  const rememberOpener = () => {
    const active = document.activeElement;
    openerRef.current = active instanceof HTMLElement && active !== document.body ? active : null;
  };

  const returnFocus = useCallback(() => {
    const opener = openerRef.current;
    openerRef.current = null;
    // A button in the strip sticks to the top: without this Chrome scrolls the page to where the strip began.
    if (opener?.isConnected) opener.focus({ preventScroll: true });
    else if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  }, []);

  const openRail = () => {
    rememberOpener();
    setRail(true);
    requestFocus('chapter');
  };

  const closeRail = () => {
    setRail(false);
    returnFocus();
  };

  const openSheet = (target: PanelFocusRequest['target'] = 'chapter') => {
    if (!isSheetOpen) rememberOpener();
    setIsSheetOpen(true);
    requestFocus(target);
  };

  const openFind = () => {
    if (!isWide || isSheetOpen) {
      openSheet('field');
      return;
    }
    rememberOpener();
    setRail(true);
    requestFocus('field');
  };

  const closeSheet = useCallback(() => {
    setIsSheetOpen(false);
    returnFocus();
  }, [returnFocus]);

  const openChapters = () => {
    if (!railShown) {
      openSheet();
      return;
    }
    rememberOpener();
    requestFocus('chapter');
  };

  const toggleSheet = () => (isSheetOpen ? closeSheet() : openSheet());

  const toggleWithKey = () => {
    if (isSheetOpen) closeSheet();
    else if (!isWide) openSheet();
    else if (railShown) closeRail();
    else openRail();
  };

  return { railShown, railClosed: isWide && hasToc && !isRailOpen, isSheetOpen, isSheetModal, focusRequest, openRail, closeRail, openChapters, openFind, toggleSheet, closeSheet, toggleWithKey, returnFocus };
};
