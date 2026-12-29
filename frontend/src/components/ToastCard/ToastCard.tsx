import { useLayoutEffect, useRef } from 'react';
import { roomAbovePill, roomAtTop, roomOfListenButton, useReservedRoom } from '../../hooks/reservedRoom';
import type { ToastPlacement } from '../../utils/toastPlacement';
import { heldHandlers } from '../PillOffers/heldHandlers';
import styles from './ToastCard.module.css';

interface ToastCardProps {
  placement: ToastPlacement;
  /** For one that goes by itself: it is pointed at, or has the keyboard's focus. */
  onHeldChange?: (held: boolean) => void;
  children: React.ReactNode;
}

const PLACEMENT_CLASS: Record<ToastPlacement, string> = { corner: styles.toast, abovePill: `${styles.toast} ${styles.abovePill}`, top: `${styles.toast} ${styles.top}` };

/** The box every toast is in. At the top of the window it tells the player's panel how much room it takes, so the two never overlap. */
export const ToastCard = ({ placement, onHeldChange, children }: ToastCardProps) => {
  const cardRef = useRef<HTMLDivElement>(null);
  const atTop = placement === 'top';
  const ofListenButton = useReservedRoom(roomOfListenButton);
  const abovePill = useReservedRoom(roomAbovePill) + ofListenButton;

  useLayoutEffect(() => {
    const card = cardRef.current;
    if (!atTop || !card) return;
    const reserve = () => roomAtTop.set(card.offsetTop + card.offsetHeight);
    reserve();
    const observer = new ResizeObserver(reserve);
    observer.observe(card);
    return () => {
      observer.disconnect();
      roomAtTop.set(0);
    };
  }, [atTop]);

  // A press outside the pill closes the panel, which would send the card back down before the click lands on it.
  const keepPanelOpen = atTop ? (event: React.PointerEvent) => event.stopPropagation() : undefined;

  return <div ref={cardRef} className={PLACEMENT_CLASS[placement]} style={{ '--above-pill': `${abovePill}px` } as React.CSSProperties} onPointerDown={keepPanelOpen} {...(onHeldChange && heldHandlers(onHeldChange))}>{children}</div>;
};
