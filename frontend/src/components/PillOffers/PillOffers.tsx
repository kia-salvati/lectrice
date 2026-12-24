import { useLayoutEffect, useRef } from 'react';
import { roomAbovePill } from '../../hooks/reservedRoom';
import styles from './PillOffers.module.css';

interface PillOffersProps {
  /** Over the text above the pill, or as the first line of the open panel. */
  isFloating: boolean;
  children: React.ReactNode;
}

/** Between the offers, the pill and a toast. */
const GAP_PX = 8;

/** What is offered for some seconds: the way back after a jump, and what was just done with a bookmark. Toasts make room for them. */
export const PillOffers = ({ isFloating, children }: PillOffersProps) => {
  const offersRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const offers = offersRef.current;
    if (!isFloating || !offers) return;
    const reserve = () => roomAbovePill.set(offers.offsetHeight + GAP_PX);
    reserve();
    const sizes = new ResizeObserver(reserve);
    sizes.observe(offers);
    return () => {
      sizes.disconnect();
      roomAbovePill.set(0);
    };
  }, [isFloating]);

  return <div ref={offersRef} className={isFloating ? `${styles.offers} ${styles.floating}` : styles.offers}>{children}</div>;
};
