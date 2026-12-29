import type { ClipPlayer } from './clipPlayer';
import { volumeSetting } from './settings';

/** How far an element is faded: 1 not at all, 0 silent. */
const fades = new WeakMap<HTMLAudioElement, number>();

/** When its volume was last set here. */
const setAt = new WeakMap<HTMLAudioElement, number>();
const wanted = (audio: HTMLAudioElement): number => ((fades.get(audio) ?? 1) * volumeSetting.get()) / 100;

const apply = (audio: HTMLAudioElement): void => {
  setAt.set(audio, performance.now());
  audio.volume = wanted(audio);
};

/**
 * WebKitGTK gives each new volume to the sound server and takes what comes back for a change of its own. With several one after the other the
 * answer to the one before can come last, and the element keeps that: with the AppImage's WebKitGTK 2.50 every second fade left the voice next to silent for good.
 * So long after a change another volume is such an answer; later it is somebody at the computer's own volume control, who is right.
 */
const ANSWERS_WITHIN_MS = 1000;
/** The sound server rounds. */
const SAME_VOLUME = 0.02;
const holdAgainstLateAnswers = (audio: HTMLAudioElement): void => {
  audio.addEventListener('volumechange', () => {
    const isAnswer = performance.now() - (setAt.get(audio) ?? -Infinity) < ANSWERS_WITHIN_MS;
    if (isAnswer && Math.abs(audio.volume - wanted(audio)) > SAME_VOLUME) audio.volume = wanted(audio);
  });
};

/**
 * The player speaks at the volume that is set, for the life of the page. Nothing else sets an element's volume, so a fade always ends where it began.
 *
 * WebKitGTK leaves a volume that was never changed to the sound server, which remembers the program's last one: after an end in the middle
 * of a fade the next start would be silent, with a volume of 1. So it is changed once here, also when the full one is set.
 */
export const withSetVolume = (player: ClipPlayer): ClipPlayer => {
  player.audio.volume = 0;
  apply(player.audio);
  holdAgainstLateAnswers(player.audio);
  volumeSetting.subscribe(() => apply(player.audio));
  return player;
};

/** A part of the volume that is set, 0 to 1. */
export const setFade = (audio: HTMLAudioElement, part: number): void => {
  fades.set(audio, part);
  apply(audio);
};
