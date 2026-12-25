import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { hasErrorName, toAppError } from '../api/errors';
import type { AppError } from '../api/errors';
import { SECONDS_PER_CHAR } from '../config/constants';
import type { OpenedDocument, ReadAloud } from '../types/document';
import type { JumpHistory } from '../utils/jumpHistory';
import type { Move } from '../utils/moves';
import { buildPlaybackOrder, resolvePlayable, secondsLeft } from '../utils/playbackOrder';
import type { PlaybackOrder } from '../utils/playbackOrder';
import type { PlaybackStatus } from '../utils/playerStatus';
import { speedRate } from '../utils/speed';
import { readAloudSetting, speedSetting } from './settings';
import { useStepBack } from './useStepBack';
import { useStoredSetting } from './storedSetting';
import { playbackFailure, useAudioElement, useStart } from './useAudioElement';
import { useMediaSession } from './useMediaSession';
import { useReadingPlace } from './useReadingPlace';
import { useSavedPosition } from './useSavedPosition';
import { useSentenceAudio } from './useSentenceAudio';
import { useSettling } from './useSettling';
import { useSleepTimer } from './useSleepTimer';
import type { SleepTimer } from './useSleepTimer';

interface UsePlaybackArgs {
  document: OpenedDocument;
  /** Null until the voice list says which voice to use: nothing is requested and play is refused meanwhile. */
  voiceId: string | null;
  /** False while the engine is checking or failed: play is refused and no audio is requested. */
  canPlay: boolean;
  onEngineUnavailable: () => void;
}

export interface Playback {
  /** Always a playable sentence of the current order, or null if nothing is playable. */
  currentSentenceId: number | null;
  /** Index in document.blocks of the block being read (for highlighting code/table boxes and cues). */
  currentBlockIndex: number | null;
  currentPageIndex: number | null;
  /** 0-based position in the playback order, and its length. */
  position: number;
  playableCount: number;
  status: PlaybackStatus;
  /** Whole percent, the same for every book. */
  speedPercent: number;
  /** "Read code & tables aloud". */
  readAloud: ReadAloud;
  secondsLeft: number;
  /** What is read, in order: for time estimates between two sentences (the chapter's "min left"). */
  order: PlaybackOrder;
  /** Audio for the current sentence could not be made or played. Engine failures go to onEngineUnavailable instead. */
  audioError: AppError | null;
  /** Why the place in the book can't be saved. */
  placeProblem: string | null;
  dismissPlaceProblem: () => void;
  sleep: SleepTimer;
  /** The way back after a jump, and the page it leads to. */
  jumps: JumpHistory;
  backPageIndex: number | null;
  togglePlay: () => void;
  /** Pauses for a note that is being written, if it plays. */
  waitForNote: () => void;
  /** The note is written: it plays on if it had to wait, unless the reader pressed play or pause meanwhile or went somewhere else. */
  goOnAfterNote: () => void;
  /** Every step and jump the reader makes. It plays on from there, or stays paused. */
  moveTo: (move: Move) => void;
  setSpeedPercent: (percent: number) => void;
  setReadAloud: (readAloud: ReadAloud) => void;
  retryAudio: () => void;
  skipFailedSentence: () => void;
}

/**
 * What the reader wants. `start`: Play was pressed and the clip is being opened. Nothing is drawn anew until it is open, because WebKitGTK needs
 * up to a third of a second to draw the page of a long book, and the sound would come only after that.
 */
type Wish = 'pause' | 'start' | 'play';
/** A clip that takes longer to open is not waited for: the reader must see that Play was pressed. */
const START_SHOWN_AFTER_MS = 250;

const playbackStatus = ({ ended, wish, isLoaded, isAtHand }: { ended: boolean; wish: Wish; isLoaded: boolean; isAtHand: boolean }): PlaybackStatus => {
  if (ended) return 'ended';
  if (wish === 'pause' || (wish === 'start' && isAtHand)) return 'paused';
  return isLoaded ? 'playing' : 'preparing';
};

/** Reading a book aloud: joins the place in the book, its sound and the saved position, and holds whether the reader wants it to play. */
export const usePlayback = ({ document, voiceId, canPlay: engineCanPlay, onEngineUnavailable }: UsePlaybackArgs): Playback => {
  const canPlay = engineCanPlay && voiceId !== null;
  const [readAloud, setReadAloud] = useStoredSetting(readAloudSetting);
  const [speedPercent, setSpeedPercent] = useStoredSetting(speedSetting);
  const rate = speedRate(speedPercent);
  const [wish, setWish] = useState<Wish>('pause');
  const [audioError, setAudioError] = useState<AppError | null>(null);

  const order = useMemo(() => buildPlaybackOrder(document, readAloud), [document, readAloud]);
  const place = useReadingPlace(order, document.lastSentenceId);
  const { currentSentenceId, ended } = place;

  const player = useAudioElement({
    rate,
    onOpened: () => {
      if (holdsCurrent()) setWish((last) => (last === 'start' ? 'play' : last));
    },
    onEnded: () => {
      if (!holdsCurrent()) return;
      // The sleep timer pauses at the next sentence, so Play goes on from there.
      const isTimeToSleep = sleep.stopsNow();
      if (!place.advance() || isTimeToSleep) setWish('pause');
    },
    onUnplayable: (failure) => {
      const isCurrent = holdsCurrent();
      drop();
      if (!isCurrent) return;
      setWish('pause');
      setAudioError(failure);
    },
  });

  // The engine failing (canPlay false) stops playback without extra state.
  const isPlaying = wish !== 'pause' && canPlay;
  const start = useStart(player.audio, (cause) => {
    console.error('Audio play() failed', cause);
    setWish('pause');
    if (!(cause instanceof DOMException && cause.name === 'NotAllowedError')) setAudioError(playbackFailure(player.audio, cause));
  });
  const { isLoaded, isAtHand, holdsCurrent, reload, drop } = useSentenceAudio({
    player,
    documentId: document.id,
    order,
    currentSentenceId,
    voiceId,
    rate,
    readAloud,
    isEnabled: canPlay,
    isWanted: isPlaying,
    onIn: start,
    onFailed: (cause) => {
      setWish('pause');
      if (hasErrorName(cause, 'SpeechEngineUnavailable')) {
        onEngineUnavailable();
        return;
      }
      console.error('Sentence audio failed', cause);
      setAudioError(toAppError(cause));
    },
  });

  useEffect(() => {
    if (wish !== 'start') return;
    const timer = setTimeout(() => setWish('play'), START_SHOWN_AFTER_MS);
    return () => clearTimeout(timer);
  }, [wish]);
  const isInOrder = isPlaying && isLoaded;
  useEffect(() => {
    if (isInOrder) start();
    else player.audio.pause();
  }, [player, isInOrder, start]);

  const status = playbackStatus({ ended, wish: isPlaying ? wish : 'pause', isLoaded, isAtHand });
  const sleep = useSleepTimer({ audio: player.audio, toc: document.toc, order, currentSentenceId, isSounding: status === 'playing' });

  const { save: savePosition, heardAt, movedInSilence, problem: placeProblem, dismissProblem: dismissPlaceProblem } = useSavedPosition(document, currentSentenceId, status === 'playing');
  const stepsBack = useStepBack({ order, toc: document.toc, currentSentenceId, heardAt, sound: { voiceId, speedPercent, readAloud } });
  useSettling(place.jumps, status === 'playing', place.settleHere);

  /** Paused by `waitForNote`, and nobody has asked for anything else since. */
  const isWaitingRef = useRef(false);

  const pause = useCallback(() => {
    isWaitingRef.current = false;
    setWish('pause');
    savePosition();
  }, [savePosition]);

  const play = () => {
    isWaitingRef.current = false;
    if (!canPlay || currentSentenceId === null) return;
    setAudioError(null);
    const steps = stepsBack();
    if (ended) place.startOver();
    else if (steps > 0) place.stepBack(steps);
    // After a failure nothing else asks for the audio again; a request that is still under way is shared.
    if (!isAtHand) reload();
    // A clip that was paused in the middle is open.
    setWish(isLoaded ? 'play' : 'start');
  };

  const togglePlay = () => (isPlaying ? pause() : play());

  const waitForNote = () => {
    if (!isPlaying) return;
    pause();
    isWaitingRef.current = true;
  };
  const goOnAfterNote = () => {
    if (isWaitingRef.current) play();
  };

  const { moveTo: movePlace } = place;
  const moveTo = useCallback((move: Move) => {
    if (!movePlace(move)) return;
    isWaitingRef.current = false;
    setAudioError(null);
    if (!isPlaying) movedInSilence();
  }, [movePlace, isPlaying, movedInSilence]);
  const next = useCallback(() => moveTo({ kind: 'step', by: 1 }), [moveTo]);
  const previous = useCallback(() => moveTo({ kind: 'step', by: -1 }), [moveTo]);

  const retryAudio = useCallback(() => {
    setAudioError(null);
    reload();
    setWish(canPlay ? 'start' : 'pause');
  }, [canPlay, reload]);

  const skipFailedSentence = useCallback(() => {
    next();
    setWish(canPlay ? 'start' : 'pause');
  }, [next, canPlay]);

  useMediaSession({ title: document.title, status, play, pause, next, previous });

  const backTo = place.jumps.backTo === null ? null : resolvePlayable(order, place.jumps.backTo);
  const position = currentSentenceId === null ? 0 : order.positionOf.get(currentSentenceId) ?? 0;

  return {
    currentSentenceId,
    currentBlockIndex: currentSentenceId === null ? null : order.blockIndexAt[position] ?? null,
    currentPageIndex: currentSentenceId === null ? null : order.pageIndexOf.get(currentSentenceId) ?? null,
    position,
    playableCount: order.sentenceIds.length,
    status,
    speedPercent,
    readAloud,
    secondsLeft: currentSentenceId === null ? 0 : secondsLeft(order, currentSentenceId, rate, SECONDS_PER_CHAR),
    order,
    audioError,
    placeProblem,
    dismissPlaceProblem,
    sleep,
    jumps: place.jumps,
    backPageIndex: backTo === null ? null : order.pageIndexOf.get(backTo) ?? null,
    togglePlay,
    waitForNote,
    goOnAfterNote,
    moveTo,
    setSpeedPercent,
    setReadAloud,
    retryAudio,
    skipFailedSentence,
  };
};
