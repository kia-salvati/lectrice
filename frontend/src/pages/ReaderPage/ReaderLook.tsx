import { useCallback, useRef } from 'react';
import { createPortal } from 'react-dom';
import { LookPanel } from '../../components/PageLook/LookPanel';
import { StripButton } from '../../components/ReaderStrip/StripButton';
import { useEscapeKey } from '../../hooks/useEscapeKey';
import styles from './ReaderPage.module.css';

interface ReaderLookProps {
  /** The place in the strip, left of the gear. */
  stripSlot: HTMLElement | null;
  isOpen: boolean;
  /** Not while something else takes the key first. */
  closesWithEscape: boolean;
  isRailShown: boolean;
  onOpen: () => void;
  onClose: () => void;
}

const PANEL_ID = 'look-panel';

/** "Aa" and its panel. In the strip both, so Tab goes from the button into the panel. */
export const ReaderLook = ({ stripSlot, isOpen, closesWithEscape, isRailShown, onOpen, onClose }: ReaderLookProps) => {
  const buttonRef = useRef<HTMLButtonElement>(null);
  const closeWithKey = useCallback(() => {
    onClose();
    // As in `useChaptersPanel`: the strip sticks to the top.
    buttonRef.current?.focus({ preventScroll: true });
  }, [onClose]);
  useEscapeKey(closeWithKey, isOpen && closesWithEscape);

  return stripSlot && createPortal(
    <>
      <StripButton ref={buttonRef} icon={<span className={styles.letters} aria-hidden="true">Aa</span>} label="How the page looks" title="How the page looks" panel={{ id: PANEL_ID, isOpen }} onPress={isOpen ? onClose : onOpen} />
      {isOpen && <LookPanel id={PANEL_ID} isRailShown={isRailShown} />}
    </>,
    stripSlot,
  );
};
