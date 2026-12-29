import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api';
import { isAbortError } from '../api/errors';
import { PREFETCH_AHEAD } from '../config/constants';
import type { SentenceClip } from '../api/contract';
import type { DocumentId, ReadAloud } from '../types/document';
import { clipGapMs } from '../utils/clipGap';
import { prefetchWindow } from '../utils/playbackOrder';
import type { PlaybackOrder } from '../utils/playbackOrder';
import type { PauseStyle } from '../utils/timeLeft';
import { createSentenceAudioBuffer, holdsSentence } from './sentenceAudioBuffer';
import type { LoadedAudio, SentenceAudioBuffer } from './sentenceAudioBuffer';
import type { ClipPlayer } from './clipPlayer';

const CLIP_GAP_MS = clipGapMs(navigator.userAgent);

interface UseSentenceAudioArgs {
  player: ClipPlayer;
  documentId: DocumentId;
  order: PlaybackOrder;
  currentSentenceId: number | null;
  voiceId: string | null;
  rate: number;
  readAloud: ReadAloud;
  pauses: PauseStyle;
  /** Another number: some sentences are read in other words now. */
  correctionsVersion: number;
  /** False: nothing is requested. */
  isEnabled: boolean;
  /** The reader wants to hear the sentence now. Until then its clip is fetched but not put into the element, see `ClipPlayer`. */
  isWanted: boolean;
  /** The current sentence is in the element, to be played now. */
  onIn: () => void;
  onFailed: (cause: unknown) => void;
}

/** The sentence that was fetched last, in the sound of its buffer. */
interface FetchedClip { buffer: SentenceAudioBuffer; sentenceId: number; clip: SentenceClip; }

export interface SentenceAudio {
  /** The element holds the current sentence. */
  isLoaded: boolean;
  /** Its clip is there, in the element or for it. */
  isAtHand: boolean;
  /** The same at this moment, for events of the element: they may be about a sentence that was left just now. */
  holdsCurrent: () => boolean;
  /** So much of the end of what the element holds is the pause before the next sentence, in ms at 1×. */
  pauseMs: number;
  /** Asks for the current sentence again. */
  reload: () => void;
  /** What the element holds can't be played. */
  drop: () => void;
}

/** Fetches the current sentence's audio and the next ones ahead, and puts the current one into the element when it is to be heard. */
export const useSentenceAudio = ({ player, documentId, order, currentSentenceId, voiceId, rate, readAloud, pauses, correctionsVersion, isEnabled, isWanted, onIn, onFailed }: UseSentenceAudioArgs): SentenceAudio => {
  const [loaded, setLoaded] = useState<LoadedAudio | null>(null);
  const [fetched, setFetched] = useState<FetchedClip | null>(null);
  const [reloadToken, setReloadToken] = useState(0);
  /** `loaded` without waiting for the next render. */
  const loadedRef = useRef<LoadedAudio | null>(null);
  const setInElement = useCallback((next: LoadedAudio | null) => {
    loadedRef.current = next;
    setLoaded(next);
  }, []);
  const latestRef = useRef({ rate, isWanted, onIn, onFailed });
  useLayoutEffect(() => {
    latestRef.current = { rate, isWanted, onIn, onFailed };
  });
  const putIn = useCallback(({ buffer, sentenceId, clip }: FetchedClip, token: number) => {
    player.put(clip.audio, () => {
      player.setRate(latestRef.current.rate);
      setInElement({ documentId, buffer, sentenceId, reloadToken: token, pauseMs: clip.pauseMs });
      latestRef.current.onIn();
    });
  }, [player, documentId, setInElement]);

  const buffer = useMemo(
    () => (voiceId === null ? null : createSentenceAudioBuffer(api.getSentenceAudio, { documentId, voiceId, readAloud, pauses, clipGapMs: CLIP_GAP_MS })),
    // The server knows the corrections: the same request brings other words after a switch.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
    [documentId, voiceId, readAloud, pauses, correctionsVersion],
  );
  useEffect(() => () => buffer?.clear(), [buffer]);
  const hasAskedRef = useRef(false);
  // The server goes on making the next minutes of a book until it hears that nobody is in it any more, and an export would wait for them.
  useEffect(() => () => {
    if (!hasAskedRef.current) return;
    hasAskedRef.current = false;
    api.stopReadAhead(documentId).catch((cause: unknown) => console.warn('Read-ahead could not be stopped', cause));
  }, [documentId]);
  // Declared before the load effect so the first request already carries the right rate.
  useEffect(() => buffer?.setRate(rate), [buffer, rate]);

  // Fetch the current sentence and the next ones. Nothing is requested while the engine is down: health already says so,
  // and every audio request would only fail the same way.
  useEffect(() => {
    if (buffer === null || currentSentenceId === null || !isEnabled) return;
    let cancelled = false;
    // A switch that changes the order but not the current sentence only moves the prefetch window: reloading the
    // element would pause it with nothing left to start it again.
    const alreadyLoaded = holdsSentence(loadedRef.current, documentId, currentSentenceId, reloadToken);
    if (!alreadyLoaded) {
      player.audio.pause();
      // Whoever comes back to a sentence hears it from its start.
      setInElement(null);
    }
    hasAskedRef.current = true;
    const wanted = prefetchWindow(order, currentSentenceId, PREFETCH_AHEAD);
    buffer.keepOnly(wanted);
    // After a change of the sound the element goes on with the sentence as it was: making it again would only keep the
    // next sentences waiting.
    const playsOn = alreadyLoaded && loadedRef.current?.buffer !== buffer;
    const current = playsOn ? Promise.resolve(null) : buffer.get(currentSentenceId);
    current.then((clip) => {
      if (cancelled || alreadyLoaded || clip === null) return;
      const next = { buffer, sentenceId: currentSentenceId, clip };
      setFetched(next);
      // Not only after the next render: the pause between two sentences would be longer.
      if (latestRef.current.isWanted) putIn(next, reloadToken);
    }).catch((error: unknown) => {
      if (!cancelled && !alreadyLoaded && !isAbortError(error)) latestRef.current.onFailed(error);
    });
    // The prefetches wait for the current sentence: the server makes one at a time, and requests sent together may
    // reach it in any order, so the sentence the listener waits for could otherwise come last.
    const prefetchRest = () => {
      if (cancelled) return;
      for (const sentenceId of wanted.slice(1)) {
        buffer.get(sentenceId).catch((error: unknown) => {
          if (!isAbortError(error)) console.warn('Prefetch failed; will retry when needed', error);
        });
      }
    };
    current.then(prefetchRest, prefetchRest);
    return () => {
      cancelled = true;
      player.withdraw();
    };
  }, [player, buffer, documentId, order, currentSentenceId, reloadToken, isEnabled, setInElement, putIn]);

  const isLoaded = holdsSentence(loaded, documentId, currentSentenceId, reloadToken);
  const isFetched = fetched !== null && fetched.buffer === buffer && fetched.sentenceId === currentSentenceId;
  const clipToPut = isWanted && isEnabled && isFetched && !isLoaded ? fetched : null;
  // Before the page is drawn: in a long book that takes WebKit a while, and the clip would be opened only after it.
  useLayoutEffect(() => {
    if (clipToPut === null) return;
    putIn(clipToPut, reloadToken);
    return player.withdraw;
  }, [player, clipToPut, reloadToken, putIn]);
  // On pause: a clip of which nothing was heard yet would wait in the element, too, so Play puts it in again.
  useEffect(() => {
    if (!isWanted) return;
    return () => {
      if (!player.isHeard()) setInElement(null);
    };
  }, [player, isWanted, setInElement]);

  const reload = useCallback(() => setReloadToken((token) => token + 1), []);
  const drop = useCallback(() => setInElement(null), [setInElement]);
  const holdsCurrent = () => holdsSentence(loadedRef.current, documentId, currentSentenceId, reloadToken);

  return { isLoaded, isAtHand: isLoaded || isFetched, holdsCurrent, pauseMs: loaded?.pauseMs ?? 0, reload, drop };
};
