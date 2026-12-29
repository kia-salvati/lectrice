import { isAbortError } from '../api/errors';
import { isWebKitGtk } from '../utils/clipGap';
import { restOfWav } from '../utils/restOfWav';

export interface ClipListener {
  /** The clip that was put in is open: what is asked of the element now happens at once. */
  onOpened?: () => void;
  /** The clip was played to its end. */
  onEnded: () => void;
  /** The clip can't be opened or played on. Nothing is heard until another one is put in. */
  onFailed: () => void;
}

/** An audio element whose clips are changed by nobody else. Not React. */
export interface ClipPlayer {
  /** To pause, to set the volume, and to ask. Its start and its speed are the player's. */
  readonly audio: HTMLAudioElement;
  /** Starts the clip that was put in, or goes on where it was paused. */
  play: () => Promise<void>;
  /** For all clips from now on. The one that is heard follows at once, or a moment after the last of several changes. */
  setRate: (rate: number) => void;
  /** Puts a clip in, to be played at once, as soon as the element may be touched, and says so. Only the clip that was asked for last gets in. */
  put: (clip: Blob, onIn: () => void) => void;
  /** Forgets the clip that waits to get in. The one in the element stays. */
  withdraw: () => void;
  /** Something of the clip in the element was heard, so it may stand paused. */
  isHeard: () => boolean;
  /** Silent at once, and empty as soon as the element may be touched. */
  empty: () => void;
  /** One listener at a time. Answers how to stop listening. */
  listen: (listener: ClipListener) => () => void;
}

/**
 * Where the position of a played clip may stop for good without `ended`, in seconds of the clip before its end, and how long it has to stand there
 * until the clip is over. First the quiet that every clip ends with (`EDGE_AFTER_MS` in the core): nothing can be lost there. Before that a word
 * may still be heard, so a sound that only stutters gets more time. A healthy clip stood 88 ms at most (`quality-of-life-page.md`).
 */
const LOST_ENDS = [
  { lastSeconds: 0.09, standsMs: 200 },
  { lastSeconds: 0.5, standsMs: 1000 },
] as const;
const NEAR_END_SECONDS = LOST_ENDS[1].lastSeconds;
/**
 * Anywhere else a sound whose position stands for so long has stopped by itself: the clip goes on anew from there, but not more often than that.
 * Healthy ones stood 0.5 s at most, on a computer with far too much to do.
 */
const STOPPED_AFTER_MS = 3000;
const MOST_NEW_STARTS = 3;
/** How often the position is looked at near the end, and before that at least: the speed may change on the way. */
const LOOK_NEAR_MS = 50;
const LOOK_FAR_MS = 1000;
/**
 * A look may come so much too late and still count in full: a hidden window may get a timer only once a second. What is above that is not counted,
 * because the computer slept or has too much to do.
 */
const LATE_LOOK_MS = 600;
/** Several changes of the speed, one after the other, are heard as one. */
const SPEED_SETTLES_MS = 150;

/**
 * Make one for the life of the page, not one for each book or clip.
 *
 * WebKitGTK stands still for good when a clip is replaced or taken away while it is being opened: the page's thread waits for the thread
 * that opens the clip, and that one for the page's. So a clip stays until its length is known or it has failed, with its data.
 *
 * And no clip may wait in the element for its first `play()`: put it in when it is to be heard. The clock of GStreamer before 1.24
 * (Ubuntu 22.04, Debian 12, our AppImage) runs while a clip waits, and after `play()` it is silent for as long as it had waited.
 * Once it has played, a clip can be paused for any time.
 *
 * And a clip that stands at its end is over, also when nobody says so: on a busy computer GStreamer 1.20 (Ubuntu 22.04, our AppImage)
 * can lose the end of a clip. Then the event never comes, not after another `play()` either, and the position stops at the end or a little
 * before it, more often at higher speeds. Whoever says it first, a clip is over once: a second time would leave out a sentence.
 *
 * And with WebKitGTK no clip that was heard may be stopped and started again. PulseAudio's library before 17 (Ubuntu 22.04, Debian 12, our AppImage)
 * can tell an impossible time when it is asked in the first moment after a sound that has played goes on. That is the clock of the clip from then on, and
 * the next stop and start of the same clip is silent for good: neither Play nor another speed nor another place helps, only another clip. For WebKitGTK
 * a change of the speed is such a stop and start, too. So what is left of the clip is put in as a new one: a gap of a tenth of a second, no word lost.
 */
export const createClipPlayer = (): ClipPlayer => {
  const needsNewClips = isWebKitGtk(navigator.userAgent);
  const audio = new Audio();
  audio.preload = 'auto';
  // The answer is known. Asking starts WebKitGTK's sound system, which takes a moment and would otherwise delay the first Play.
  audio.canPlayType('audio/wav');
  /** The one in the element; null also when it can't be played. */
  let clip: Blob | null = null;
  let url: string | null = null;
  /** It is what was left of one that was heard. */
  let isRest = false;
  /** How often it went on anew because its sound had stopped by itself. */
  let newStarts = 0;
  let isOpening = false;
  let waiting: { clip: Blob; onIn: () => void } | null = null;
  let isToBeEmptied = false;
  /** It was said that the clip in the element is over. */
  let isOver = false;
  let listener: ClipListener | null = null;

  const fill = (next: Blob) => {
    const before = url;
    clip = next;
    url = URL.createObjectURL(next);
    isOpening = true;
    isOver = false;
    audio.src = url;
    if (before !== null) URL.revokeObjectURL(before);
  };
  const change = () => {
    if (isOpening) return;
    const next = waiting;
    waiting = null;
    if (next !== null) {
      isRest = false;
      newStarts = 0;
      fill(next.clip);
      next.onIn();
    } else if (isToBeEmptied && url !== null) {
      audio.removeAttribute('src');
      audio.load();
      URL.revokeObjectURL(url);
      url = null;
      clip = null;
    }
    isToBeEmptied = false;
  };
  /** What is left of the clip, to be put in as a new one. Null: none is open. */
  const rest = (): Blob | null => (clip === null || isOpening ? null : restOfWav(clip, audio.currentTime / audio.duration));
  const playRest = (left: Blob): Promise<void> => {
    fill(left);
    isRest = true;
    return audio.play();
  };
  /** The clip that is heard goes on from where it is, without a press on Play. */
  const goOnAnew = () => {
    const left = rest();
    if (left === null) return;
    playRest(left).catch((cause: unknown) => {
      if (!isAbortError(cause)) listener?.onFailed();
    });
  };

  let speedChange: ReturnType<typeof setTimeout> | undefined;
  /** What isn't heard now begins at the new speed anyway. */
  const followSpeed = () => {
    if (!audio.paused && !isOver && audio.playbackRate !== audio.defaultPlaybackRate) goOnAnew();
  };

  audio.addEventListener('loadedmetadata', () => {
    isOpening = false;
    listener?.onOpened?.();
    change();
  });
  const tellEnd = () => {
    // While a clip is being opened, it can only be the end of the one before that comes late.
    if (isOver || isOpening) return;
    isOver = true;
    listener?.onEnded();
  };
  audio.addEventListener('ended', tellEnd);

  let nextLook: ReturnType<typeof setTimeout> | undefined;
  const stopLooking = () => clearTimeout(nextLook);
  const watchPosition = () => {
    stopLooking();
    let stoodAt = NaN;
    let stoodMs = 0;
    let lookedAt = performance.now();
    let waitedMs = 0;
    const look = () => {
      const { currentTime, duration, playbackRate } = audio;
      const left = duration - currentTime;
      const now = performance.now();
      stoodMs = currentTime === stoodAt ? stoodMs + Math.min(now - lookedAt, waitedMs + LATE_LOOK_MS) : 0;
      stoodAt = currentTime;
      lookedAt = now;
      if (currentTime > 0 && LOST_ENDS.some(({ lastSeconds, standsMs }) => left <= lastSeconds && stoodMs >= standsMs)) {
        console.warn(`A clip was over and the browser did not say so, ${left.toFixed(3)} s before its end`);
        tellEnd();
        return;
      }
      if (stoodMs >= STOPPED_AFTER_MS) {
        console.warn(`The sound of a clip had stopped by itself, ${left.toFixed(3)} s before its end`);
        newStarts += 1;
        if (newStarts > MOST_NEW_STARTS) listener?.onFailed();
        else goOnAnew();
        return;
      }
      const msToNear = ((left - NEAR_END_SECONDS) / playbackRate) * 1000;
      // Its length may come a moment later than its beginning.
      waitedMs = Number.isFinite(msToNear) ? Math.min(LOOK_FAR_MS, Math.max(LOOK_NEAR_MS, msToNear)) : LOOK_FAR_MS;
      nextLook = setTimeout(look, waitedMs);
    };
    look();
  };
  // A clip that is being opened has no length yet.
  audio.addEventListener('loadedmetadata', () => {
    if (!audio.paused && !isOpening) watchPosition();
  });
  audio.addEventListener('play', () => {
    isOver = false;
    if (!isOpening) watchPosition();
  });
  for (const event of ['pause', 'ended', 'emptied']) audio.addEventListener(event, stopLooking);
  audio.addEventListener('error', () => {
    // An empty element has nothing that could fail.
    if (url === null) return;
    isOpening = false;
    clip = null;
    listener?.onFailed();
    change();
  });

  return {
    audio,
    play: () => {
      const left = needsNewClips && audio.paused ? rest() : null;
      return left === null ? audio.play() : playRest(left);
    },
    setRate: (rate) => {
      clearTimeout(speedChange);
      // A new source takes this one over.
      audio.defaultPlaybackRate = rate;
      if (needsNewClips && clip !== null && !isOpening) speedChange = setTimeout(followSpeed, SPEED_SETTLES_MS);
      else audio.playbackRate = rate;
    },
    put: (next, onIn) => {
      waiting = { clip: next, onIn };
      change();
    },
    withdraw: () => {
      waiting = null;
    },
    isHeard: () => isRest || audio.currentTime > 0,
    empty: () => {
      audio.pause();
      waiting = null;
      isToBeEmptied = true;
      change();
    },
    listen: (next) => {
      listener = next;
      return () => {
        if (listener === next) listener = null;
      };
    },
  };
};
