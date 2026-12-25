import { useCallback, useEffect, useRef, useState } from 'react';
import { ClientError, isAbortError } from '../api/errors';
import { createClipPlayer } from './clipPlayer';
import type { ClipPlayer } from './clipPlayer';

/** Loading a new source resets `playbackRate` to `defaultPlaybackRate`, so both are set. */
export const setPlaybackRate = (audio: HTMLAudioElement, rate: number): void => {
  audio.defaultPlaybackRate = rate;
  audio.playbackRate = rate;
};

export const setVolume = (audio: HTMLAudioElement, volume: number): void => {
  audio.volume = volume;
};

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

/** The audio element for reading a book. It keeps the playback rate, and is silent and empty once the book is left. */
export const useAudioElement = ({ rate, onOpened, onEnded, onUnplayable }: UseAudioElementArgs): ClipPlayer => {
  const [player] = useState(() => (bookPlayer ??= createClipPlayer()));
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

  useEffect(() => setPlaybackRate(player.audio, rate), [player, rate]);

  return player;
};

/** Starts the element, or goes on. `onRefused` hears why the browser didn't. */
export const useStart = (audio: HTMLAudioElement, onRefused: (cause: unknown) => void): (() => void) => {
  const onRefusedRef = useRef(onRefused);
  useEffect(() => {
    onRefusedRef.current = onRefused;
  });
  return useCallback(() => {
    audio.play().catch((error: unknown) => {
      // AbortError: play() was interrupted by pause() or a new src, which is expected when jumping.
      if (!isAbortError(error)) onRefusedRef.current(error);
    });
  }, [audio]);
};
