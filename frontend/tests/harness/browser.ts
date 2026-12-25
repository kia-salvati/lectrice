/**
 * Just enough of a browser for React to run a hook whose component draws nothing. Import it before `react-dom`.
 * Screens are not tested with it.
 */
class FakeElement extends EventTarget {
  nodeType = 1;
  nodeName = 'DIV';
  tagName = 'DIV';
  ownerDocument: unknown = null;
}

const page = new EventTarget();
const body = new FakeElement();
const fakeDocument = Object.assign(new EventTarget(), { nodeType: 9, body, activeElement: body, title: '', defaultView: globalThis, querySelector: () => null });

const stored = new Map<string, string>();

/** Heard so far when the sound has just begun: more than nothing, and too little to change a sum. */
const FIRST_SOUND_SECONDS = Number.MIN_VALUE;

/** What the page asked the audio element to do. The page keeps one for its whole life, so the tests of a file share it. */
export class FakeAudio extends EventTarget {
  static current: FakeAudio;
  /** A clip stays "being opened" until the test calls `open`. Otherwise it is open a moment after it was set. */
  opensByHand = false;
  isOpening = false;
  /** How often a clip was replaced or taken away while it was being opened: each time WebKitGTK may stand still for good. */
  touchedWhileOpening = 0;
  src: string | null = null;
  preload = '';
  playbackRate = 1;
  defaultPlaybackRate = 1;
  paused = true;
  volume = 1;
  readyState = 4;
  /** Seconds of the loaded sentence at 1×; the tests move `currentTime` themselves. */
  duration = 10;
  currentTime = 0;
  /** How often a source was set: a sentence that goes on playing must not be loaded again. */
  loads = 0;
  /** False: `play()` was called, but the sound hasn't begun yet. */
  soundsAtOnce = true;
  /** How long the clips waited in the element for their first `play()`, in ms: GStreamer before 1.24 is silent for as long after it. */
  waits: number[] = [];
  private putInAt = 0;
  private wasPlayed = false;

  constructor() {
    super();
    FakeAudio.current = this;
    return new Proxy(this, {
      set: (audio, name, value) => {
        if (name === 'src') {
          audio.loads += 1;
          audio.startOver();
          audio.isOpening = true;
          audio.currentTime = 0;
          audio.wasPlayed = false;
          audio.putInAt = Date.now();
          if (!audio.opensByHand) queueMicrotask(() => audio.open());
          // As in a browser: a new source resets the rate and stops what played.
          audio.playbackRate = audio.defaultPlaybackRate;
          audio.paused = true;
        }
        return Reflect.set(audio, name, value);
      },
      get: (audio, name) => {
        const value: unknown = Reflect.get(audio, name);
        return typeof value === 'function' ? value.bind(audio) : value;
      },
    });
  }

  /** As in WebKit: true from the last moment on, whether or not the event ever comes. */
  get ended(): boolean { return this.currentTime >= this.duration; }
  getAttribute(): string | null { return this.src; }
  canPlayType(): string { return 'maybe'; }
  removeAttribute(): void { this.src = null; }
  load(): void {
    this.startOver();
    this.paused = true;
  }
  pause(): void {
    if (this.paused) return;
    this.paused = true;
    this.dispatchEvent(new Event('pause'));
  }
  play(): Promise<void> {
    if (this.paused) this.dispatchEvent(new Event('play'));
    this.paused = false;
    if (!this.wasPlayed) this.waits.push(Date.now() - this.putInAt);
    this.wasPlayed = true;
    if (this.soundsAtOnce) this.currentTime ||= FIRST_SOUND_SECONDS;
    return Promise.resolve();
  }
  /** Its length is known. */
  open(): void {
    if (!this.isOpening) return;
    this.isOpening = false;
    this.dispatchEvent(new Event('loadedmetadata'));
  }
  private startOver(): void {
    if (this.isOpening) this.touchedWhileOpening += 1;
    this.isOpening = false;
  }
}

class FakeMediaMetadata {
  title: string;
  constructor({ title }: { title: string }) { this.title = title; }
}

type MediaAction = 'play' | 'pause' | 'nexttrack' | 'previoustrack';
const mediaHandlers = new Map<string, (() => void) | null>();
export const mediaSession = {
  metadata: null as FakeMediaMetadata | null,
  playbackState: 'none',
  setActionHandler: (action: string, handler: (() => void) | null) => { mediaHandlers.set(action, handler); },
};
/** The system's media key or control. */
export const pressMediaKey = (action: MediaAction): void => mediaHandlers.get(action)?.();

export const storage = {
  getItem: (key: string): string | null => stored.get(key) ?? null,
  setItem: (key: string, value: string) => { stored.set(key, value); },
  clear: () => stored.clear(),
};

const sessionMap = new Map<string, string>();
/** Outlives a reload of the page. */
export const sessionValues = {
  getItem: (key: string): string | null => sessionMap.get(key) ?? null,
  setItem: (key: string, value: string) => { sessionMap.set(key, value); },
  removeItem: (key: string) => { sessionMap.delete(key); },
};

export const newContainer = (): Element => Object.assign(new FakeElement(), { ownerDocument: fakeDocument }) as unknown as Element;

const define = (name: string, value: unknown) => Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
define('window', globalThis);
define('document', fakeDocument);
define('localStorage', storage);
define('sessionStorage', sessionValues);
define('Audio', FakeAudio);
define('MediaMetadata', FakeMediaMetadata);
define('HTMLIFrameElement', class {});
define('addEventListener', page.addEventListener.bind(page));
define('removeEventListener', page.removeEventListener.bind(page));
define('dispatchEvent', page.dispatchEvent.bind(page));
Object.defineProperty(navigator, 'mediaSession', { value: mediaSession, configurable: true });
define('IS_REACT_ACT_ENVIRONMENT', true);
