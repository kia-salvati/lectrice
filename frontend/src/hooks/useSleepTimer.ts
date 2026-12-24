import { useCallback, useEffect, useRef, useState } from 'react';
import type { TocEntry } from '../types/document';
import { stepFrom } from '../utils/playbackOrder';
import type { PlaybackOrder } from '../utils/playbackOrder';
import { SLEEP_FADE_MS, fadeVolume, sleepMsLeft, stopsAfterSentence, toMinutesLeft } from '../utils/sleepTimer';
import type { SleepChoice } from '../utils/sleepTimer';
import { formatClock } from '../utils/time';
import { chapterLabel, entryEndSentenceId, tocLocation } from '../utils/toc';
import type { ChapterLabel } from '../utils/toc';
import { setVolume } from './useAudioElement';

const TICK_MS = 1000;
const FADE_TICK_MS = 100;

/** How long the sentence in the element is still heard; null until its length is known, a moment after it was loaded. */
const sentenceMsLeft = (audio: HTMLAudioElement): number | null => {
  const msLeft = ((audio.duration - audio.currentTime) * 1000) / audio.playbackRate;
  return Number.isFinite(msLeft) ? msLeft : null;
};

/** For the menu and the pill. */
export interface SleepTimer {
  choice: SleepChoice;
  /** Playing time that is left, rounded up; null unless the timer counts time. 0: this sentence is the last. */
  minutesLeft: number | null;
  /** "23:41", if it plays on without a pause. */
  stopsAt: string;
  /** The chapter "end of chapter" is about; null where the book has none. */
  chapter: ChapterLabel | null;
  choose: (choice: SleepChoice) => void;
}

interface UseSleepTimerArgs {
  audio: HTMLAudioElement;
  toc: readonly TocEntry[];
  order: PlaybackOrder;
  currentSentenceId: number | null;
  /** A sentence is heard right now: only this time counts. */
  isSounding: boolean;
}

/**
 * Stops playback after some playing time or with the chapter, at the end of a sentence that fades out. Time is read
 * from the clock at every tick and at every sentence's end, because browsers slow the ticks of a hidden window down.
 */
export const useSleepTimer = ({ audio, toc, order, currentSentenceId, isSounding }: UseSleepTimerArgs): SleepTimer & { stopsNow: () => boolean } => {
  const [choice, setChoice] = useState<SleepChoice>('off');
  const [minutesLeft, setMinutesLeft] = useState<number | null>(null);
  const [stopsAt, setStopsAt] = useState('');
  /** The sentence that plays is the last one. */
  const [isLast, setIsLast] = useState(false);
  const playedMsRef = useRef(0);
  const soundingSinceRef = useRef<number | null>(null);

  const playedMs = useCallback(() => playedMsRef.current + (soundingSinceRef.current === null ? 0 : performance.now() - soundingSinceRef.current), []);
  const location = tocLocation(toc, currentSentenceId);
  const chapterEndSentenceId = location === null ? null : entryEndSentenceId(toc, location.chapterIndex);
  const nextSentenceId = currentSentenceId === null ? null : stepFrom(order, currentSentenceId, 1);

  const show = useCallback((msLeft: number | null) => {
    setMinutesLeft(msLeft === null ? null : toMinutesLeft(msLeft));
    setStopsAt(msLeft === null ? '' : formatClock(new Date(Date.now() + msLeft)));
  }, []);

  const choose = useCallback((next: SleepChoice) => {
    playedMsRef.current = 0;
    if (soundingSinceRef.current !== null) soundingSinceRef.current = performance.now();
    setChoice(next);
    setIsLast(false);
    show(sleepMsLeft(next, 0));
  }, [show]);

  useEffect(() => {
    if (!isSounding) return;
    const since = performance.now();
    soundingSinceRef.current = since;
    return () => {
      playedMsRef.current += performance.now() - (soundingSinceRef.current ?? since);
      soundingSinceRef.current = null;
    };
  }, [isSounding]);

  useEffect(() => {
    if (!isSounding) return;
    const look = () => {
      const played = playedMs();
      show(sleepMsLeft(choice, played));
      setIsLast(stopsAfterSentence({ choice, playedMs: played, sentenceMsLeft: sentenceMsLeft(audio) ?? 0, nextSentenceId, chapterEndSentenceId }));
    };
    look();
    const tick = setInterval(look, TICK_MS);
    const events = ['durationchange', 'ratechange'];
    events.forEach((event) => audio.addEventListener(event, look));
    return () => {
      clearInterval(tick);
      events.forEach((event) => audio.removeEventListener(event, look));
    };
  }, [audio, isSounding, choice, show, playedMs, nextSentenceId, chapterEndSentenceId]);

  const fades = isSounding && isLast;
  useEffect(() => {
    if (!fades) return;
    let spanMs: number | null = null;
    const fade = () => {
      const msLeft = sentenceMsLeft(audio);
      if (msLeft === null) return;
      spanMs ??= Math.min(SLEEP_FADE_MS, msLeft);
      setVolume(audio, fadeVolume(msLeft, spanMs));
    };
    fade();
    const tick = setInterval(fade, FADE_TICK_MS);
    return () => {
      clearInterval(tick);
      setVolume(audio, 1);
    };
  }, [audio, fades, currentSentenceId]);

  /** The sentence has ended: whether playback pauses here. The timer is off again then, and at the end of the book. */
  const stopsNow = () => {
    // A sentence that has faded is the last one, also when the clock is a moment short of it.
    const stops = isLast || stopsAfterSentence({ choice, playedMs: playedMs(), sentenceMsLeft: 0, nextSentenceId, chapterEndSentenceId });
    if (stops || nextSentenceId === null) choose('off');
    return stops;
  };

  return { choice, minutesLeft, stopsAt, chapter: location === null ? null : chapterLabel(toc[location.chapterIndex].title), choose, stopsNow };
};
