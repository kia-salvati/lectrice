import { useEffect, useRef } from 'react';
import { SETTLE_MS } from '../utils/jumpHistory';
import type { JumpHistory } from '../utils/jumpHistory';

/** Half a minute of sound after a jump means the reader stays here. Pauses in between don't count. */
export const useSettling = ({ backTo, arrival }: JumpHistory, isSounding: boolean, onSettled: () => void): void => {
  const heardRef = useRef({ arrival, ms: 0 });
  const isWaiting = backTo !== null && isSounding;
  useEffect(() => {
    if (!isWaiting) return;
    if (heardRef.current.arrival !== arrival) heardRef.current = { arrival, ms: 0 };
    const since = performance.now();
    const timer = setTimeout(onSettled, Math.max(0, SETTLE_MS - heardRef.current.ms));
    return () => {
      clearTimeout(timer);
      heardRef.current.ms += performance.now() - since;
    };
  }, [isWaiting, arrival, onSettled]);
};
