import { useEffect, useState } from 'react';

/** Whether something has been going on for `ms`: what is over sooner is not worth a word. */
export const useLasts = (isGoingOn: boolean, ms: number): boolean => {
  const [lasts, setLasts] = useState(false);
  useEffect(() => {
    if (!isGoingOn) return;
    const timer = setTimeout(() => setLasts(true), ms);
    return () => {
      clearTimeout(timer);
      setLasts(false);
    };
  }, [isGoingOn, ms]);
  return isGoingOn && lasts;
};
