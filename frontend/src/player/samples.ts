import { api } from '../api';
import { toAppError } from '../api/errors';
import { createClipPlayer } from '../hooks/clipPlayer';
import { withSetVolume } from '../hooks/loudness';
import { playbackFailure } from '../hooks/useAudioElement';
import type { HeardSample } from '../types/voice';
import type { PauseStyle } from '../utils/timeLeft';

/** The list of voices, or the button, that a sample was asked for from. */
export type SampleOwner = object;
interface RunningSample { owner: SampleOwner; heard: HeardSample; }

interface SampleRequest {
  owner: SampleOwner;
  voiceId: string;
  /** With them it says a title and three sentences. */
  pauses?: PauseStyle;
  /** It couldn't be made or played. */
  onFailed: () => void;
}

export interface Samples {
  subscribe: (listener: () => void) => () => void;
  running: () => RunningSample | null;
  /** The one before is over, whoever asked for it. */
  hear: (request: SampleRequest) => void;
  stop: () => void;
}

/** Not the element that reads books: the clip of a book that waits stays in there, so the book goes on in the middle of its sentence. */
const createSamples = (): Samples => {
  const player = withSetVolume(createClipPlayer());
  const listeners = new Set<() => void>();
  let running: RunningSample | null = null;
  /** Aborted: nothing that comes of the last request counts any more. */
  let controller = new AbortController();

  const tell = (next: RunningSample | null) => {
    running = next;
    listeners.forEach((listener) => listener());
  };

  const stop = () => {
    if (running === null) return;
    controller.abort();
    player.empty();
    tell(null);
  };

  const hear = ({ owner, voiceId, pauses, onFailed }: SampleRequest) => {
    stop();
    controller = new AbortController();
    const { signal } = controller;
    tell({ owner, heard: { voiceId, isPlaying: false } });
    const fail = (cause: unknown) => {
      if (signal.aborted) return;
      console.error('Voice sample failed', toAppError(cause).name);
      stop();
      onFailed();
    };
    /** Until then the element may still tell about the sample before. */
    let isIn = false;
    player.listen({
      onEnded: () => {
        if (isIn && !signal.aborted) stop();
      },
      onFailed: () => {
        if (isIn) fail(playbackFailure(player.audio, player.audio.error));
      },
    });
    api.getVoiceSample({ voiceId, pauses }, signal).then((clip) => {
      if (signal.aborted) return;
      player.put(clip, () => {
        isIn = true;
        player.play().then(() => {
          if (!signal.aborted) tell({ owner, heard: { voiceId, isPlaying: true } });
        }, (cause: unknown) => fail(playbackFailure(player.audio, cause)));
      });
    }).catch(fail);
  };

  return {
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    running: () => running,
    hear,
    stop,
  };
};

let ofPage: Samples | null = null;
/** One for the life of the page, however many lists of voices are open: over the panel of a book there may be the settings with "Hear it". */
export const samplesOfPage = (): Samples => (ofPage ??= createSamples());
