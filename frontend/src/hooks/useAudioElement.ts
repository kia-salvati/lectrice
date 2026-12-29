import { useCallback, useEffect, useRef, useState } from 'react';
import { ClientError, isAbortError } from '../api/errors';
import { createClipPlayer } from './clipPlayer';
import type { ClipPlayer } from './clipPlayer';
import { withSetVolume } from './loudness';

/** The clips are WAV files of our own: once the browser knows how long one is, only the way to the loudspeaker is left to fail. */
export const playbackFailure = (audio: HTMLAudioElement, cause?: unknown): ClientError =>
  new ClientError(audio.readyState > 0 ? 'SoundOutputFailed' : 'AudioPlaybackFailed', { cause });

interface UseAudioElementArgs {
  rate: number;
  /** The clip in the element is open. */
  onOpened: () => void;
  /** The clip in the element was played to its end. */
  onEnded: () => void;
  /** The browser can't play the clip in the element, which plays nothing more until another one is put in. */
  onUnplayable: (failure: ClientError) => void;
}

/** The one that reads books aloud: every book gets the same, because the one before may still be busy with its last clip. */
let bookPlayer: ClipPlayer | null = null;

/** What is left of the clip that is heard. Until its end the voice needs nothing from the page's thread. 0: none is heard just now. */
export const msLeftOfClip = (): number => {
  if (bookPlayer === null || bookPlayer.audio.paused) return 0;
  const { currentTime, duration, playbackRate } = bookPlayer.audio;
  return Number.isFinite(duration) ? ((duration - currentTime) / playbackRate) * 1000 : 0;
};

/** The audio element for reading a book. It keeps the playback rate, and is silent and empty once the book is left. */
export const useAudioElement = ({ rate, onOpened, onEnded, onUnplayable }: UseAudioElementArgs): ClipPlayer => {
  const [player] = useState(() => (bookPlayer ??= withSetVolume(createClipPlayer())));
  const handlersRef = useRef({ onOpened, onEnded, onUnplayable });
  useEffect(() => {
    handlersRef.current = { onOpened, onEnded, onUnplayable };
  });

  useEffect(() => {
    const stopListening = player.listen({
      onOpened: () => handlersRef.current.onOpened(),
      onEnded: () => handlersRef.current.onEnded(),
      onFailed: () => handlersRef.current.onUnplayable(playbackFailure(player.audio, player.audio.error)),
    });
    return () => {
      stopListening();
      player.empty();
    };
  }, [player]);

  useEffect(() => player.setRate(rate), [player, rate]);

  return player;
};

/** Starts the clip in the player, or goes on. `onRefused` hears why the browser didn't. */
export const useStart = (player: ClipPlayer, onRefused: (cause: unknown) => void): (() => void) => {
  const onRefusedRef = useRef(onRefused);
  useEffect(() => {
    onRefusedRef.current = onRefused;
  });
  return useCallback(() => {
    player.play().catch((error: unknown) => {
      // AbortError: play() was interrupted by pause() or a new src, which is expected when jumping.
      if (!isAbortError(error)) onRefusedRef.current(error);
    });
  }, [player]);
};
