import { useCallback, useEffect, useRef, useState } from 'react';
import type { ReaderShell } from './readerShell';

export interface PlayerPanel {
  isOpen: boolean;
  setOpen: (open: boolean) => void;
  /** What the reader chose for the export section since the panel opened; null leaves it to whether the book has an export. */
  exportChoice: boolean | null;
  chooseExport: (open: boolean) => void;
  exportRef: React.RefObject<HTMLElement | null>;
}

/** View state of the ⋯ panel, and the shell's wish to open it at the export. */
export const usePlayerPanel = (shell: ReaderShell | undefined): PlayerPanel => {
  const [isOpen, setIsOpen] = useState(false);
  const [exportChoice, chooseExport] = useState<boolean | null>(null);
  const exportRef = useRef<HTMLElement>(null);

  const setOpen = useCallback((open: boolean) => {
    setIsOpen(open);
    if (!open) chooseExport(null);
  }, []);

  // The panel opens in this render; its export section is scrolled into view once it is on screen.
  const openAtExport = shell?.openAtExport ?? false;
  const onOpenedAtExport = shell?.onOpenedAtExport;
  if (openAtExport && !(isOpen && exportChoice === true)) {
    setIsOpen(true);
    chooseExport(true);
  }
  useEffect(() => {
    if (!openAtExport) return;
    exportRef.current?.scrollIntoView({ block: 'nearest' });
    onOpenedAtExport?.();
  }, [openAtExport, onOpenedAtExport]);

  return { isOpen, setOpen, exportChoice, chooseExport, exportRef };
};
