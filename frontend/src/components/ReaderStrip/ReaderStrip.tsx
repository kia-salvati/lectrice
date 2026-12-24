import { useLayoutEffect, useRef } from 'react';
import { roomOfStrip } from '../../hooks/reservedRoom';
import { BackArrowIcon, GearIcon } from '../icons/icons';
import styles from './ReaderStrip.module.css';
import { StripButton } from './StripButton';

interface ReaderStripProps {
  onLibrary: () => void;
  /** Without it there is no gear: the web page has no settings. */
  onOpenSettings?: () => void;
  /** Gets the place beside "Library", for a button that only the open book knows of. */
  chaptersRef: React.Ref<HTMLSpanElement>;
}

/** B1.2-A: the ways out of a book, always there: while it opens, plays, scrolls and when it can't be opened. */
export const ReaderStrip = ({ onLibrary, onOpenSettings, chaptersRef }: ReaderStripProps) => {
  const stripRef = useRef<HTMLElement>(null);

  useLayoutEffect(() => {
    const strip = stripRef.current;
    if (!strip) return;
    const sizes = new ResizeObserver(() => roomOfStrip.set(strip.offsetHeight));
    sizes.observe(strip);
    return () => {
      sizes.disconnect();
      roomOfStrip.set(0);
    };
  }, []);

  return (
    <header ref={stripRef} className={styles.strip}>
      <StripButton icon={<BackArrowIcon />} label="Back to the library" onPress={onLibrary}>Library</StripButton>
      <span ref={chaptersRef} className={styles.chapters} />
      {onOpenSettings && <span className={styles.settings}><StripButton icon={<GearIcon />} label="Settings" title="Settings (Ctrl ,)" onPress={onOpenSettings} /></span>}
    </header>
  );
};
