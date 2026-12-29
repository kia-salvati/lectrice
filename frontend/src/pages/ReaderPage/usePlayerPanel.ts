import { useCallback, useEffect, useRef, useState } from 'react';
import type { ReaderShell } from './readerShell';

export interface PlayerPanel {
  isOpen: boolean;
  setOpen: (open: boolean) => void;
  /** What the reader chose for the export section since the panel opened; null leaves it to whether the book has an export. */
  exportChoice: boolean | null;
  chooseExport: (open: boolean) => void;
  exportRef: React.RefObject<HTMLElement | null>;
  /** The list of voices in place of the panel's groups. `left`: it was open since the panel opened. */
  voiceList: 'unopened' | 'open' | 'left';
  openVoices: () => void;
  leaveVoices: () => void;
}

/** View state of the ⋯ panel, and the shell's wish to open it at the export. `isHeard`: this book is the one in the player, whose panel it is. */
export const usePlayerPanel = (shell: ReaderShell | undefined, isHeard: boolean): PlayerPanel => {
  const [isOpen, setIsOpen] = useState(false);
  const [exportChoice, chooseExport] = useState<boolean | null>(null);
  const exportRef = useRef<HTMLElement>(null);
  const [voiceList, setVoiceList] = useState<PlayerPanel['voiceList']>('unopened');

  const setOpen = useCallback((open: boolean) => {
    setIsOpen(open);
    setVoiceList('unopened');
    if (!open) chooseExport(null);
  }, []);
  // Another book took over: the panel went with the pill, and must not be there by itself when this book is listened to again.
  if (isOpen && !isHeard) setOpen(false);

  // The panel opens in this render; its export section is scrolled into view once it is on screen.
  const openAtExport = shell?.openAtExport ?? false;
  const onOpenedAtExport = shell?.onOpenedAtExport;
  if (openAtExport && !(isOpen && exportChoice === true && voiceList !== 'open')) {
    setIsOpen(true);
    setVoiceList('unopened');
    chooseExport(true);
  }
  useEffect(() => {
    if (!openAtExport) return;
    exportRef.current?.scrollIntoView({ block: 'nearest' });
    onOpenedAtExport?.();
  }, [openAtExport, onOpenedAtExport]);

  const openVoices = useCallback(() => setVoiceList('open'), []);
  const leaveVoices = useCallback(() => setVoiceList('left'), []);

  return { isOpen, setOpen, exportChoice, chooseExport, exportRef, voiceList, openVoices, leaveVoices };
};
