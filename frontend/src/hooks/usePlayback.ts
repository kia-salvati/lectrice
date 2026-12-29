import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { toAppError } from '../api/errors';
import type { OpenedDocument, ReadAloud } from '../types/document';
import { answerToFailure } from '../utils/audioErrors';
import type { SentenceTry, VoiceFailure } from '../utils/audioErrors';
import type { JumpHistory } from '../utils/jumpHistory';
import type { Move } from '../utils/moves';
import { documentTitle } from '../utils/documentTitle';
import { buildPlaybackOrder, resolvePlayable, secondsLeft } from '../utils/playbackOrder';
import type { PlaybackOrder } from '../utils/playbackOrder';
import type { PlaybackStatus } from '../utils/playerStatus';
import { speedRate } from '../utils/speed';
import { tocLocation } from '../utils/toc';
import { readAloudSetting, speedSetting, usePauses } from './settings';
import { useCorrectionsVersion } from './corrections';
import { useStepBack } from './useStepBack';
import { useStoredSetting } from './storedSetting';
import { playbackFailure, useAudioElement, useStart } from './useAudioElement';
import type { SleepClock } from './sleepClock';
import { useMediaSession } from './useMediaSession';
import { useReadingPlace } from './useReadingPlace';
import { useSavedPosition } from './useSavedPosition';
import { useSentenceAudio } from './useSentenceAudio';
import { useSettling } from './useSettling';
import { PREPARING_SHOWN_AFTER_MS, useShownStatus } from './useShownStatus';
import { useSleepTimer } from './useSleepTimer';
import type { SleepTimer } from './useSleepTimer';

interface UsePlaybackArgs {
  document: OpenedDocument;
  /** It was read to its end already and stands there. */
  isFinished?: boolean;
  /** Null until the voice list says which voice to use: nothing is requested and play is refused meanwhile. */
  voiceId: string | null;
  /** False while the engine is checking or failed: play is refused and no audio is requested. */
  canPlay: boolean;
  /** It isn't known yet whether there is a voice, or it is being loaded: Play waits for it. */
  isVoiceComing?: boolean;
  /** Play was pressed without a voice: loads it. Null: nothing can be done, and play is refused. */
  bringVoice?: (() => void) | null;
  /** Of the player, for all books. */
  sleepClock: SleepClock;
  onEngineUnavailable: () => void;
  /** The model doesn't have this voice. Resolves once `voiceId` is one that it has. */
  onVoiceUnknown: (voiceId: string) => Promise<void>;
  /** The server has another text of this book. Resolves once `document` is that one, or the book is played anew. */
  onBookOutdated: () => Promise<void>;
  onSentenceLeftOut: () => void;
  /** Somebody wants to hear this book: its Play, "Try again", a media key. Not when the reading goes on by itself. */
  onPlayPressed?: () => void;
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
  /** The voice stopped by itself. Null again as soon as the reader asks for anything. */
  failure: VoiceFailure | null;
  /** Why the place in the book can't be saved. */
  placeProblem: string | null;
  dismissPlaceProblem: () => void;
  sleep: SleepTimer;
  /** The way back after a jump, and the page it leads to. */
  jumps: JumpHistory;
  backPageIndex: number | null;
  /** The reader wants it to be read. Already while `status` still says paused, because the first clip is being opened: for decisions, not to be drawn. */
  isWanted: boolean;
  /** Somebody pressed Play. */
  play: () => void;
  /** Its reading begins without a press on Play here; held, it waits until `goOn`, as after `wait`. */
  begin: (isHeld: boolean) => void;
  togglePlay: () => void;
  /** Pauses and saves the place, for a book that is about to go. */
  stop: () => Promise<void>;
  /** Saves nothing any more: its sentence numbers are those of a text that is gone. */
  forgetPlace: () => void;
  /** When the place was last heard, in ms; null if the reader only moved there. */
  heardAt: () => number | null;
  /** Pauses while a note is written or a voice sample is heard, if it plays. */
  wait: () => void;
  /** That is over: it plays on if it had to wait, unless the reader pressed play or pause meanwhile or went somewhere else. */
  goOn: () => void;
  /** Asked at the moment of an event: it had to wait, and will go on by itself. */
  isWaiting: () => boolean;
  /** Every step and jump the reader makes. It plays on from there, or stays paused. */
  moveTo: (move: Move) => void;
  setSpeedPercent: (percent: number) => void;
  setReadAloud: (readAloud: ReadAloud) => void;
}

/**
 * What the reader wants. `start`: Play was pressed and the clip is being opened. Nothing is drawn anew until it is open, because WebKitGTK needs
 * up to a third of a second to draw the page of a long book, and the sound would come only after that.
 */
type Wish = 'pause' | 'start' | 'play';

/** What was done already about sentences that can't be heard. */
interface FailuresSoFar { sentenceId: number | null; tried: readonly SentenceTry[]; leftOut: number; }
const NO_VOICE: VoiceFailure = { reason: 'noVoice', detail: '' };
const NO_FAILURES: FailuresSoFar = { sentenceId: null, tried: [], leftOut: 0 };

const playbackStatus = ({ ended, wish, isLoaded, isAtHand }: { ended: boolean; wish: Wish; isLoaded: boolean; isAtHand: boolean }): PlaybackStatus => {
  if (ended) return 'ended';
  if (wish === 'pause' || (wish === 'start' && isAtHand)) return 'paused';
  return isLoaded ? 'playing' : 'preparing';
};

/** Reading a book aloud: joins the place in the book, its sound and the saved position, and holds whether the reader wants it to play. */
export const usePlayback = ({ document, isFinished = false, voiceId, canPlay: engineCanPlay, isVoiceComing = false, bringVoice = null, sleepClock, onEngineUnavailable, onVoiceUnknown, onBookOutdated, onSentenceLeftOut, onPlayPressed }: UsePlaybackArgs): Playback => {
  const canPlay = engineCanPlay && voiceId !== null;
  const [readAloud, setReadAloud] = useStoredSetting(readAloudSetting);
  const [speedPercent, setSpeedPercent] = useStoredSetting(speedSetting);
  const rate = speedRate(speedPercent);
  const pauses = usePauses();
  const correctionsVersion = useCorrectionsVersion();
  const [wish, setWish] = useState<Wish>('pause');
  /** Play was pressed, and there is no voice yet. */
  const [waitsForVoice, setWaitsForVoice] = useState(false);
  const [failure, setFailure] = useState<VoiceFailure | null>(null);
  const failuresRef = useRef(NO_FAILURES);
  const onSentenceFailedRef = useRef((_cause: unknown) => {});

  const { blocks } = document;
  const order = useMemo(() => buildPlaybackOrder({ blocks }, readAloud), [blocks, readAloud]);
  const place = useReadingPlace(order, document.lastSentenceId, isFinished);
  const { currentSentenceId, ended } = place;

  const player = useAudioElement({
    rate,
    onOpened: () => {
      if (holdsCurrent()) setWish((last) => (last === 'start' ? 'play' : last));
    },
    onEnded: () => {
      if (!holdsCurrent()) return;
      failuresRef.current = NO_FAILURES;
      goOnAfterSentence();
    },
    onUnplayable: (cause) => {
      const isCurrent = holdsCurrent();
      drop();
      if (isCurrent) onSentenceFailedRef.current(cause);
    },
  });

  const isPlaying = wish !== 'pause' && canPlay;
  // The engine is gone. The book outlives it, and must not begin to speak by itself when there is one again, maybe much later.
  if (wish !== 'pause' && !canPlay) {
    setWish('pause');
    setFailure(NO_VOICE);
  }
  if (waitsForVoice && !canPlay && !isVoiceComing) {
    setWaitsForVoice(false);
    setFailure(NO_VOICE);
  }
  const { isLoaded, isAtHand, holdsCurrent, pauseMs, reload, drop } = useSentenceAudio({
    player,
    documentId: document.id,
    order,
    currentSentenceId,
    voiceId,
    rate,
    readAloud,
    pauses,
    correctionsVersion,
    isEnabled: canPlay,
    isWanted: isPlaying,
    onIn: () => start(),
    onFailed: (cause) => onSentenceFailedRef.current(cause),
  });

  const start = useStart(player, (cause) => {
    console.error('Audio play() failed', cause);
    if (cause instanceof DOMException && cause.name === 'NotAllowedError') {
      setWish('pause');
      return;
    }
    // The element tells the same failure with an event, too: whoever comes first drops the clip.
    if (!holdsCurrent()) return;
    drop();
    onSentenceFailedRef.current(playbackFailure(player.audio, cause));
  });

  /** The sentence is over, or it is left out. */
  const goOnAfterSentence = () => {
    // The sleep timer pauses at the next sentence, so Play goes on from there.
    const isTimeToSleep = sleep.stopsNow();
    if (!place.advance() || isTimeToSleep) setWish('pause');
  };

  useEffect(() => {
    if (wish !== 'start') return;
    const timer = setTimeout(() => setWish('play'), PREPARING_SHOWN_AFTER_MS);
    return () => clearTimeout(timer);
  }, [wish]);
  const isInOrder = isPlaying && isLoaded;
  useEffect(() => {
    if (isInOrder) start();
    else player.audio.pause();
  }, [player, isInOrder, start]);

  const status = waitsForVoice ? 'preparing' : playbackStatus({ ended, wish: isPlaying ? wish : 'pause', isLoaded, isAtHand });
  const shownStatus = useShownStatus(status);
  const sleep = useSleepTimer({ clock: sleepClock, audio: player.audio, pauseMs, toc: document.toc, order, currentSentenceId, isSounding: status === 'playing' });

  const { save: savePosition, forget: forgetPlace, heardAt, movedInSilence, problem: placeProblem, dismissProblem: dismissPlaceProblem } = useSavedPosition(document, currentSentenceId, status === 'playing');
  const stepsBack = useStepBack({ order, toc: document.toc, currentSentenceId, heardAt, sound: { voiceId, speedPercent, readAloud, pauses } });
  useSettling(place.jumps, status === 'playing', place.settleHere);

  /** Paused by `wait` or held at its beginning, and nobody has asked for anything else since. */
  const isWaitingRef = useRef(false);
  const [, tellWaiting] = useState(false);
  const setWaiting = useCallback((isWaiting: boolean) => {
    isWaitingRef.current = isWaiting;
    // Whoever has asked `isWaiting` asks again.
    tellWaiting(isWaiting);
  }, []);

  const stop = useCallback(() => {
    setWaiting(false);
    setWish('pause');
    setWaitsForVoice(false);
    return savePosition();
  }, [savePosition, setWaiting]);
  const pause = useCallback(() => void stop(), [stop]);

  /** For an answer that comes later: whether this sentence is still the one to be read, without its sound. */
  const isMissingRef = useRef((_sentenceId: number | null): boolean => false);
  useEffect(() => {
    isMissingRef.current = (sentenceId) => sentenceId === currentSentenceId && !holdsCurrent();
  });

  const onSentenceFailed = (cause: unknown) => {
    const error = toAppError(cause);
    console.error('Sentence audio failed', error);
    const before = failuresRef.current.sentenceId === currentSentenceId ? failuresRef.current : { ...failuresRef.current, sentenceId: currentSentenceId, tried: [] };
    const answer = answerToFailure(error.name, before);
    if (answer.says === 'noVoice' && error.name !== 'VoiceUnknown') onEngineUnavailable();
    const isCure = answer.does === 'readBookAgain' || answer.does === 'defaultVoice';
    // Nobody waits for the sentence: Play asks for it again.
    if (!isPlaying && !isCure) return;

    const stopFor = (failed: VoiceFailure) => {
      pause();
      setFailure(failed);
    };
    const askAgainAfter = (cure: Promise<void>) => {
      cure.then(() => {
        if (isMissingRef.current(currentSentenceId)) reload();
      }, (reason: unknown) => {
        const { name, message } = toAppError(reason);
        console.error('The book could not be read again', name);
        if (isPlaying && isMissingRef.current(currentSentenceId)) stopFor({ reason: 'noBook', detail: message });
      });
    };

    if (answer.does === 'stop') {
      stopFor({ reason: answer.says, detail: error.message });
      return;
    }
    if (answer.does === 'leaveOut') {
      failuresRef.current = { ...NO_FAILURES, leftOut: before.leftOut + 1 };
      onSentenceLeftOut();
      goOnAfterSentence();
      return;
    }
    failuresRef.current = { ...before, tried: [...before.tried, answer.does] };
    if (answer.does === 'readBookAgain') askAgainAfter(onBookOutdated());
    else if (answer.does === 'defaultVoice' && voiceId !== null) askAgainAfter(onVoiceUnknown(voiceId));
    else reload();
  };
  useEffect(() => {
    onSentenceFailedRef.current = onSentenceFailed;
  });

  /** The reader asks for something: what failed before is over. */
  const forgetFailures = useCallback(() => {
    failuresRef.current = NO_FAILURES;
    setFailure(null);
  }, []);

  const read = () => {
    setWaiting(false);
    if (currentSentenceId === null) return;
    if (!canPlay) {
      if (!isVoiceComing && bringVoice === null) return;
      forgetFailures();
      setWaitsForVoice(true);
      if (!isVoiceComing) bringVoice?.();
      return;
    }
    setWaitsForVoice(false);
    forgetFailures();
    const steps = stepsBack();
    if (ended) place.startOver();
    else if (steps > 0) place.stepBack(steps);
    // After a failure nothing else asks for the audio again; a request that is still under way is shared.
    if (!isAtHand) reload();
    // A clip that was paused in the middle is open.
    setWish(isLoaded ? 'play' : 'start');
  };

  const hasItsVoice = waitsForVoice && canPlay;
  const readRef = useRef(read);
  useEffect(() => {
    readRef.current = read;
  });
  useEffect(() => {
    if (hasItsVoice) readRef.current();
  }, [hasItsVoice]);

  const play = () => {
    onPlayPressed?.();
    read();
  };
  const begin = (isHeld: boolean) => {
    if (isHeld) setWaiting(true);
    else read();
  };

  const isWanted = isPlaying || waitsForVoice;
  const togglePlay = () => (isWanted ? pause() : play());

  const wait = () => {
    if (!isWanted) return;
    pause();
    setWaiting(true);
  };
  const goOn = () => {
    if (!isWaitingRef.current) return;
    if (canPlay || isVoiceComing) {
      read();
      return;
    }
    // Lost meanwhile. Only a person has it loaded again.
    setWaiting(false);
    setFailure(NO_VOICE);
  };
  const isWaiting = useCallback(() => isWaitingRef.current, []);

  const { moveTo: movePlace } = place;
  const moveTo = useCallback((move: Move) => {
    if (!movePlace(move)) return;
    setWaiting(false);
    forgetFailures();
    if (!isPlaying) movedInSilence();
  }, [movePlace, setWaiting, forgetFailures, isPlaying, movedInSilence]);
  const next = useCallback(() => moveTo({ kind: 'step', by: 1 }), [moveTo]);
  const previous = useCallback(() => moveTo({ kind: 'step', by: -1 }), [moveTo]);

  const location = tocLocation(document.toc, currentSentenceId);
  useMediaSession({ title: documentTitle(document), chapter: location === null ? '' : document.toc[location.chapterIndex].title, status, play, pause, next, previous });

  const backTo = place.jumps.backTo === null ? null : resolvePlayable(order, place.jumps.backTo);
  const position = currentSentenceId === null ? 0 : order.positionOf.get(currentSentenceId) ?? 0;

  return {
    currentSentenceId,
    currentBlockIndex: currentSentenceId === null ? null : order.blockIndexAt[position] ?? null,
    currentPageIndex: currentSentenceId === null ? null : order.pageIndexOf.get(currentSentenceId) ?? null,
    position,
    playableCount: order.sentenceIds.length,
    status: shownStatus,
    speedPercent,
    readAloud,
    secondsLeft: currentSentenceId === null ? 0 : secondsLeft(order, currentSentenceId, { pauses, rate }),
    order,
    failure,
    placeProblem,
    dismissPlaceProblem,
    sleep,
    jumps: place.jumps,
    backPageIndex: backTo === null ? null : order.pageIndexOf.get(backTo) ?? null,
    isWanted,
    play,
    begin,
    togglePlay,
    stop,
    forgetPlace,
    heardAt,
    wait,
    goOn,
    isWaiting,
    moveTo,
    setSpeedPercent,
    setReadAloud,
  };
};
