import { useEffect, useRef } from 'react';
import { useAnnounce } from '../../components/Announcer/useAnnounce';
import { useIsPillCovered } from '../../hooks/openDialogs';
import { useOffer } from '../../hooks/useOffer';
import type { Offer } from '../../hooks/useOffer';
import { BACK_OFFER_MS } from '../../utils/jumpHistory';
import type { JumpHistory } from '../../utils/jumpHistory';

/** The "Back to p. 37" button goes by itself some seconds after a jump. The way back itself stays. */
export const useBackOffer = ({ backTo, arrival }: JumpHistory, pageText: string | null): Offer => {
  const announce = useAnnounce();
  const offer = useOffer(backTo !== null, arrival, BACK_OFFER_MS, useIsPillCovered());

  // Said once for each jump: the button moves between the pill and the panel, and hides under the chapters.
  const saidArrivalRef = useRef(0);
  useEffect(() => {
    if (!offer.isShown || pageText === null || saidArrivalRef.current === arrival) return;
    saidArrivalRef.current = arrival;
    announce(`You can go back to ${pageText}`);
  }, [offer.isShown, arrival, pageText, announce]);

  return offer;
};
