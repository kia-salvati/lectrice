import { useEffect, useState } from 'react';
import type { PlaybackStatus } from '../utils/playerStatus';

/** A shorter wait for a clip is not shown; after a longer one the reader must see that Play was pressed, or why it is quiet. */
export const PREPARING_SHOWN_AFTER_MS = 250;

/**
 * What is drawn of the status. Between two sentences there is always a moment without a clip. Drawn as "Preparing audio…", it flickers in
 * every player, a screen reader says it, and a press is lost: the browser gives no click when what was under the pointer is replaced before the release.
 */
export const useShownStatus = (status: PlaybackStatus): PlaybackStatus => {
  const [shown, setShown] = useState(status);
  const isBetweenClips = shown === 'playing' && status === 'preparing';
  if (status !== shown && !isBetweenClips) setShown(status);
  useEffect(() => {
    if (!isBetweenClips) return;
    const timer = setTimeout(() => setShown('preparing'), PREPARING_SHOWN_AFTER_MS);
    return () => clearTimeout(timer);
  }, [isBetweenClips]);
  return isBetweenClips ? shown : status;
};
