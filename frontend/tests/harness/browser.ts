import { resolveObjectURL } from 'node:buffer';

/**
 * Just enough of a browser for React to run a hook whose component draws nothing. Import it before `react-dom`.
 * Screens are not tested with it.
 */
export class FakeElement extends EventTarget {
  nodeType = 1;
  nodeName = 'DIV';
  tagName = 'DIV';
  ownerDocument: unknown = null;
  private readonly kinds: readonly string[];
  hasFocus = true;
  /** `kinds`: the parts of a selector that it matches. */
  constructor(...kinds: string[]) {
    super();
    this.kinds = kinds;
  }
  matches(selector: string): boolean { return this.kinds.some((kind) => selector.split(', ').includes(kind)); }
  blur(): void { this.hasFocus = false; }
}

/** The modal dialogs that are open. */
export const openDialogs: FakeElement[] = [];

const page = new EventTarget();
const body = new FakeElement();
const fakeDocument = Object.assign(new EventTarget(), { nodeType: 9, body, activeElement: body, title: '', defaultView: globalThis, querySelector: (selector: string) => openDialogs.find((dialog) => dialog.matches(selector)) ?? null, querySelectorAll: (selector: string) => openDialogs.filter((dialog) => dialog.matches(selector)) });

const stored = new Map<string, string>();

export const WAV_HEAD_BYTES = 44;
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
  /** Seconds of a whole sentence at 1×; the tests move `currentTime` themselves. The page sees the length of the clip that is in, once it is open. */
  duration = 10;
  /** The size of a whole clip, for tests that send clips with sound in them. */
  static soundBytes: number | null = null;
  private part = 1;
  currentTime = 0;
  /** While it plays, a later look finds the position a hair further on. True: it stands still. */
  stands = false;
  private lookedAt = 0;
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
          audio.part = FakeAudio.soundBytes === null ? 1 : ((resolveObjectURL(String(value))?.size ?? 0) - WAV_HEAD_BYTES) / FakeAudio.soundBytes;
          if (!audio.opensByHand) queueMicrotask(() => audio.open());
          // As in a browser: a new source resets the rate and stops what played.
          audio.playbackRate = audio.defaultPlaybackRate;
          audio.paused = true;
        }
        if (name === 'currentTime') audio.lookedAt = performance.now();
        // The sound server rounds.
        return Reflect.set(audio, name, name === 'volume' ? Number(Number(value).toFixed(9)) : value);
      },
      get: (audio, name) => {
        if (name === 'currentTime') audio.goOn();
        if (name === 'duration') return audio.isOpening ? Number.NaN : audio.clipSeconds;
        const value: unknown = Reflect.get(audio, name);
        return typeof value === 'function' ? value.bind(audio) : value;
      },
    });
  }

  /** Less than `duration` for the rest of a clip. */
  get clipSeconds(): number { return this.duration * this.part; }
  /** As in WebKit: true from the last moment on, whether or not the event ever comes. */
  get ended(): boolean { return this.currentTime >= this.clipSeconds; }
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
    this.dispatchEvent(new Event('durationchange'));
    this.dispatchEvent(new Event('loadedmetadata'));
  }
  private goOn(): void {
    const now = performance.now();
    if (!this.paused && !this.stands && this.currentTime > 0 && now > this.lookedAt) this.currentTime += Math.max(FIRST_SOUND_SECONDS, this.currentTime * Number.EPSILON);
    this.lookedAt = now;
  }
  private startOver(): void {
    if (this.isOpening) this.touchedWhileOpening += 1;
    this.isOpening = false;
  }
}

class FakeMediaMetadata {
  title: string;
  artist: string;
  album: string;
  constructor({ title, artist, album }: { title: string; artist: string; album: string }) {
    this.title = title;
    this.artist = artist;
    this.album = album;
  }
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

/** A key on this element, or on nothing in particular. Answers whether the page used it. */
export const pressKey = (key: string, target: FakeElement = body, more: Partial<Record<'ctrlKey' | 'shiftKey' | 'altKey' | 'repeat', boolean>> = {}): boolean => {
  const event = Object.assign(new Event('keydown', { cancelable: true }), { key, ctrlKey: false, shiftKey: false, altKey: false, metaKey: false, repeat: false, ...more });
  Object.defineProperties(event, { target: { value: target }, composedPath: { value: () => [target, body] } });
  page.dispatchEvent(event);
  return event.defaultPrevented;
};

const define = (name: string, value: unknown) => Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
define('window', globalThis);
define('document', fakeDocument);
define('localStorage', storage);
define('sessionStorage', sessionValues);
define('location', { hash: '' });
define('Audio', FakeAudio);
define('MediaMetadata', FakeMediaMetadata);
define('Element', FakeElement);
define('HTMLElement', FakeElement);
define('HTMLIFrameElement', class {});
define('addEventListener', page.addEventListener.bind(page));
define('removeEventListener', page.removeEventListener.bind(page));
define('dispatchEvent', page.dispatchEvent.bind(page));
Object.defineProperty(navigator, 'mediaSession', { value: mediaSession, configurable: true });
define('IS_REACT_ACT_ENVIRONMENT', true);
