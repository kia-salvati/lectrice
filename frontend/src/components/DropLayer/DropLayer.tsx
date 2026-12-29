import { useLayoutEffect, useRef } from 'react';
import { useFileDrop } from '../../hooks/useFileDrop';
import type { FileDropHandlers } from '../../hooks/useFileDrop';
import styles from './DropLayer.module.css';

interface DropLayerProps extends FileDropHandlers {
  /** A book is on the screen, and stays there. */
  isInBook: boolean;
}

/** PDFs can be dropped on every screen; while they are over the window it says what happens. `App` keeps the browser from opening them itself. */
export const DropLayer = ({ isInBook, ...handlers }: DropLayerProps) => (useFileDrop(handlers) ? <DropSign isInBook={isInBook} /> : null);

const DropSign = ({ isInBook }: { isInBook: boolean }) => {
  const signRef = useRef<HTMLDivElement>(null);
  // Above an open dialog, too. Without popovers it is under it.
  useLayoutEffect(() => signRef.current?.showPopover?.(), []);
  return (
    <div ref={signRef} popover="manual" className={styles.sign} aria-hidden="true">
      <b>Drop to add it to the library</b>
      {isInBook && <span className={styles.stays}>This book stays open</span>}
    </div>
  );
};
