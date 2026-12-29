import { useLayoutEffect, useRef, useState } from 'react';
import { roomOfLookPanel } from '../../hooks/reservedRoom';
import { openArticle, setRoomAbove } from '../../utils/roomAbove';
import { ScrollBox } from '../ScrollBox/ScrollBox';
import styles from './LookPanel.module.css';
import { PageLook } from './PageLook';

interface LookPanelProps {
  /** For aria-controls on the "Aa" button. */
  id: string;
  /** The rail moves the text to the side. */
  isRailShown: boolean;
}

/** So much of the free edge at the right of the text it may cover: a bookmark sign is still seen whole. */
const MAY_COVER_PX = 32;

/** Hangs under the strip, beside the text. Without room for that it stands over it, and the sentence that is read goes below it (`clearView.ts`). */
export const LookPanel = ({ id, isRailShown }: LookPanelProps) => {
  const panelRef = useRef<HTMLDivElement>(null);
  const [coversText, setCoversText] = useState(false);

  useLayoutEffect(() => {
    const panel = panelRef.current;
    const text = document.querySelector('[data-text-width]');
    const article = openArticle();
    if (!panel || !text || !article) return;
    const look = () => {
      const { left, bottom } = panel.getBoundingClientRect();
      const covers = left < text.getBoundingClientRect().right - MAY_COVER_PX;
      setCoversText(covers);
      setRoomAbove(article, covers ? panel.offsetHeight : 0);
      roomOfLookPanel.set(covers ? bottom : 0);
    };
    look();
    const sizes = new ResizeObserver(look);
    [panel, text, document.documentElement].forEach((part) => sizes.observe(part));
    return () => {
      sizes.disconnect();
      setRoomAbove(article, 0);
      roomOfLookPanel.set(0);
    };
  }, [isRailShown]);

  return (
    <div ref={panelRef} id={id} className={coversText ? `${styles.panel} ${styles.overText}` : styles.panel} role="group" aria-label="How the page looks" data-own-scroll>
      <ScrollBox className={styles.scrolling}><PageLook /></ScrollBox>
    </div>
  );
};
