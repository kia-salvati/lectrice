import { useCallback, useEffect, useState } from 'react';
import type { TocEntry } from '../types/document';
import { stepFrom } from '../utils/playbackOrder';
import type { PlaybackOrder } from '../utils/playbackOrder';
import { SLEEP_FADE_MS, fadeVolume, sleepMsLeft, stopsAfterSentence, toMinutesLeft } from '../utils/sleepTimer';
import type { SleepChoice } from '../utils/sleepTimer';
import { formatClock } from '../utils/time';
import { chapterLabel, entryEndSentenceId, tocLocation } from '../utils/toc';
import type { ChapterLabel } from '../utils/toc';
import { setFade } from './loudness';
import type { SleepClock } from './sleepClock';

const TICK_MS = 1000;
const FADE_TICK_MS = 100;

/** How long the clip in the element still goes on, or its words, without the last `pauseMs` (at 1×); null until its length is known, a moment after it was loaded. */
const clipMsLeft = (audio: HTMLAudioElement, pauseMs = 0): number | null => {
  const msLeft = ((audio.duration - audio.currentTime) * 1000 - pauseMs) / audio.playbackRate;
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
  /** Playback pauses after the sentence that plays; it fades out. */
  isLastSentence: boolean;
  choose: (choice: SleepChoice) => void;
}

interface UseSleepTimerArgs {
  /** It outlives the book. */
  clock: SleepClock;
  audio: HTMLAudioElement;
  /** So much of the clip's end is the pause before the next sentence. It counts as heard, and the fade ends before it. */
  pauseMs: number;
  toc: readonly TocEntry[];
  order: PlaybackOrder;
  currentSentenceId: number | null;
  /** A sentence is heard right now: only this time counts. */
  isSounding: boolean;
}

const minutesIn = (msLeft: number | null): number | null => (msLeft === null ? null : toMinutesLeft(msLeft));
const stopTime = (msLeft: number | null): string => (msLeft === null ? '' : formatClock(new Date(Date.now() + msLeft)));

/**
 * Stops playback after some playing time or with the chapter, at the end of a sentence that fades out. Time is read
 * from the clock at every tick and at every sentence's end, because browsers slow the ticks of a hidden window down.
 */
export const useSleepTimer = ({ clock, audio, pauseMs, toc, order, currentSentenceId, isSounding }: UseSleepTimerArgs): SleepTimer & { stopsNow: () => boolean } => {
  const [choice, setChoice] = useState(clock.choice);
  const [minutesLeft, setMinutesLeft] = useState(() => minutesIn(sleepMsLeft(clock.choice, clock.playedMs())));
  const [stopsAt, setStopsAt] = useState(() => stopTime(sleepMsLeft(clock.choice, clock.playedMs())));
  /** The sentence that plays is the last one. */
  const [isLast, setIsLast] = useState(false);

  const location = tocLocation(toc, currentSentenceId);
  const chapterEndSentenceId = location === null ? null : entryEndSentenceId(toc, location.chapterIndex);
  const nextSentenceId = currentSentenceId === null ? null : stepFrom(order, currentSentenceId, 1);

  const show = useCallback((msLeft: number | null) => {
    setMinutesLeft(minutesIn(msLeft));
    setStopsAt(stopTime(msLeft));
  }, []);

  const choose = useCallback((next: SleepChoice) => {
    clock.choose(next);
    setChoice(next);
    setIsLast(false);
    show(sleepMsLeft(next, 0));
  }, [clock, show]);

  useEffect(() => {
    if (!isSounding) return;
    clock.setSounding(true);
    return () => clock.setSounding(false);
  }, [clock, isSounding]);

  useEffect(() => {
    if (!isSounding) return;
    const look = () => {
      const played = clock.playedMs();
      show(sleepMsLeft(choice, played));
      const sentenceMsLeft = clipMsLeft(audio);
      const stops = stopsAfterSentence({ choice, playedMs: played, sentenceMsLeft: sentenceMsLeft ?? 0, nextSentenceId, chapterEndSentenceId });
      // Another speed can have what is left of the sentence opened as a new clip. Until its length is known the fade goes on.
      setIsLast((last) => stops || (last && sentenceMsLeft === null));
    };
    look();
    const tick = setInterval(look, TICK_MS);
    const events = ['durationchange', 'ratechange'];
    events.forEach((event) => audio.addEventListener(event, look));
    return () => {
      clearInterval(tick);
      events.forEach((event) => audio.removeEventListener(event, look));
    };
  }, [clock, audio, isSounding, choice, show, nextSentenceId, chapterEndSentenceId]);

  const fades = isSounding && isLast;
  useEffect(() => {
    if (!fades) return;
    let spanMs: number | null = null;
    const fade = () => {
      const msLeft = clipMsLeft(audio, pauseMs);
      if (msLeft === null) return;
      spanMs ??= Math.min(SLEEP_FADE_MS, msLeft);
      setFade(audio, fadeVolume(msLeft, spanMs));
    };
    fade();
    const tick = setInterval(fade, FADE_TICK_MS);
    return () => {
      clearInterval(tick);
      setFade(audio, 1);
    };
  }, [audio, fades, currentSentenceId, pauseMs]);

  /** The sentence has ended: whether playback pauses here. The timer is off again then, and at the end of the book. */
  const stopsNow = () => {
    // A sentence that has faded is the last one, also when the clock is a moment short of it.
    const stops = isLast || stopsAfterSentence({ choice, playedMs: clock.playedMs(), sentenceMsLeft: 0, nextSentenceId, chapterEndSentenceId });
    if (stops || nextSentenceId === null) choose('off');
    return stops;
  };

  return { choice, minutesLeft, stopsAt, chapter: location === null ? null : chapterLabel(toc[location.chapterIndex].title), isLastSentence: isLast, choose, stopsNow };
};
