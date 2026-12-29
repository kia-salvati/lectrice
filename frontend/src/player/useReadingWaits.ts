import { useEffect } from 'react';
import { hold, isHeld } from './holds';
import type { Hold } from './holds';
import { goOnReading, holdReading } from './playerStore';

/** The heard book waits while this is needed and goes on after the last who needed it, also when the page that asked is gone. */
export const useReadingWaits = (isNeeded: boolean, what: Hold = 'note'): void => {
  useEffect(() => {
    if (!isNeeded) return;
    const letGo = hold(what);
    holdReading();
    return () => {
      letGo();
      if (!isHeld()) goOnReading();
    };
  }, [isNeeded, what]);
};
