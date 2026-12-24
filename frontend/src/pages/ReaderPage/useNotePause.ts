import { useEffect, useRef } from 'react';
import type { Playback } from '../../hooks/usePlayback';

/** Reading waits while a note is written, and goes on when its card is gone. From one card right to the next it keeps waiting. */
export const useNotePause = ({ waitForNote, goOnAfterNote }: Playback, isWriting: boolean): void => {
  const playbackRef = useRef({ waitForNote, goOnAfterNote });
  useEffect(() => {
    playbackRef.current = { waitForNote, goOnAfterNote };
  });
  useEffect(() => {
    if (isWriting) playbackRef.current.waitForNote();
    else playbackRef.current.goOnAfterNote();
  }, [isWriting]);
};
