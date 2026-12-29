import { useCallback, useState } from 'react';

export interface LookPanelState { isOpen: boolean; open: () => void; close: () => void; }

/** View state of the panel "Aa". One panel at a time, there is no room for two: another one that opens closes it. */
export const useLookPanel = (isAnotherOpen: boolean): LookPanelState => {
  const [isOpen, setIsOpen] = useState(false);
  if (isOpen && isAnotherOpen) setIsOpen(false);
  const open = useCallback(() => setIsOpen(true), []);
  const close = useCallback(() => setIsOpen(false), []);
  return { isOpen, open, close };
};
