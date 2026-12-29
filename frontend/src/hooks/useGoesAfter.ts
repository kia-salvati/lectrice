import { useEffect } from 'react';
import { useIsCovered } from './openDialogs';
import { useOffer } from './useOffer';

/** `dismiss` is called when this message was there for so long. While it is held, or a dialog covers it, its time stands still. Null: there is none. */
export const useGoesAfter = (id: number | null, ms: number, isHeld: boolean, dismiss: () => void): void => {
  const { isShown } = useOffer(id !== null, id ?? 0, ms, useIsCovered() || isHeld);
  useEffect(() => {
    if (id !== null && !isShown) dismiss();
  });
};
