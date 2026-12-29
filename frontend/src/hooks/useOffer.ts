import { useEffect, useMemo, useRef, useState } from 'react';

export interface Offer {
  isShown: boolean;
  /** The pointer or the keyboard's focus came to it, or left it: meanwhile its time stands still. */
  setHeld: (held: boolean) => void;
}

/** View state of something that is offered above the pill for `ms` and then goes by itself. Each offer has an `id` of its own. While nobody can see it (`isCovered`) its time stands still, too. */
export const useOffer = (isOffered: boolean, id: number, ms: number, isCovered: boolean): Offer => {
  const [expiredId, setExpiredId] = useState(0);
  const [isHeld, setHeld] = useState(false);
  const shownRef = useRef({ id: 0, ms: 0 });
  const isShown = isOffered && id !== expiredId;
  const standsStill = isHeld || isCovered;

  // A button that is gone can't tell that the pointer has left it.
  if (!isShown && isHeld) setHeld(false);

  useEffect(() => {
    if (!isShown || standsStill) return;
    if (shownRef.current.id !== id) shownRef.current = { id, ms: 0 };
    const since = performance.now();
    const timer = setTimeout(() => setExpiredId(id), ms - shownRef.current.ms);
    return () => {
      clearTimeout(timer);
      shownRef.current.ms += performance.now() - since;
    };
  }, [isShown, standsStill, id, ms]);

  return useMemo(() => ({ isShown, setHeld }), [isShown]);
};
