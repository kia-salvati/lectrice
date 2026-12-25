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
  /** To play, pause, and set rate and volume. */
  readonly audio: HTMLAudioElement;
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

const END_CHECK_MS = 250;
/** The position of a clip that was played may stop a moment short of its length. */
const AT_END_SECONDS = 0.05;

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
 * can lose the end of a clip that is shorter than about a second. Then `ended` is true and the event never comes.
 */
export const createClipPlayer = (): ClipPlayer => {
  const audio = new Audio();
  audio.preload = 'auto';
  // The answer is known. Asking starts WebKitGTK's sound system, which takes a moment and would otherwise delay the first Play.
  audio.canPlayType('audio/wav');
  /** Of the clip in the element. */
  let url: string | null = null;
  let isOpening = false;
  let waiting: { clip: Blob; onIn: () => void } | null = null;
  let isToBeEmptied = false;
  let listener: ClipListener | null = null;

  const change = () => {
    if (isOpening || (waiting === null && !isToBeEmptied)) return;
    const before = url;
    const next = waiting;
    waiting = null;
    isToBeEmptied = false;
    if (next !== null) {
      url = URL.createObjectURL(next.clip);
      isOpening = true;
      audio.src = url;
      next.onIn();
    } else if (url !== null) {
      url = null;
      audio.removeAttribute('src');
      audio.load();
    }
    if (before !== null) URL.revokeObjectURL(before);
  };

  audio.addEventListener('loadedmetadata', () => {
    isOpening = false;
    listener?.onOpened?.();
    change();
  });
  audio.addEventListener('ended', () => listener?.onEnded());
  let endCheck: ReturnType<typeof setInterval> | undefined;
  const stopEndCheck = () => clearInterval(endCheck);
  audio.addEventListener('play', () => {
    stopEndCheck();
    let wasAtEnd = false;
    endCheck = setInterval(() => {
      const isAtEnd = !audio.paused && audio.currentTime >= audio.duration - AT_END_SECONDS;
      if (isAtEnd && wasAtEnd) {
        stopEndCheck();
        console.warn('A clip was over and the browser did not say so');
        listener?.onEnded();
      }
      wasAtEnd = isAtEnd;
    }, END_CHECK_MS);
  });
  for (const event of ['pause', 'ended', 'emptied']) audio.addEventListener(event, stopEndCheck);
  audio.addEventListener('error', () => {
    // An empty element has nothing that could fail.
    if (url === null) return;
    isOpening = false;
    listener?.onFailed();
    change();
  });

  return {
    audio,
    put: (clip, onIn) => {
      waiting = { clip, onIn };
      change();
    },
    withdraw: () => {
      waiting = null;
    },
    isHeard: () => audio.currentTime > 0,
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
