import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { toAppError } from '../api/errors';
import { POSITION_SAVE_INTERVAL_MS } from '../config/constants';
import type { OpenedDocument } from '../types/document';
import { placeNotSavedText } from '../utils/notSavedText';
import { track } from './savedPlaces';

export interface SavedPosition {
  /** Saves the place now (on pause), and answers when it has arrived or was refused. */
  save: () => Promise<void>;
  /** From now on nothing is saved, also when the reader leaves. */
  forget: () => void;
  /** When the current place was last heard, in ms; null when the reader only moved there. */
  heardAt: () => number | null;
  /** The reader moves while nothing plays: the next place isn't one that was heard. */
  movedInSilence: () => void;
  /** Why the place can't be saved. Said once, until one is saved again. */
  problem: string | null;
  dismissProblem: () => void;
}

const wait = (ms: number) => new Promise<void>((resolve) => { setTimeout(resolve, ms); });

const toTime = (isoDate: string | null): number | null => {
  const time = isoDate === null ? NaN : Date.parse(isoDate);
  return Number.isNaN(time) ? null : time;
};

/** Saves the place as soon as it changes, on pause and when the reader leaves, together with whether it was heard. */
export const useSavedPosition = (document: OpenedDocument, currentSentenceId: number | null, isSounding: boolean): SavedPosition => {
  const { id } = document;
  const currentRef = useRef(currentSentenceId);
  useEffect(() => {
    currentRef.current = currentSentenceId;
  });
  const heardAtRef = useRef(toTime(document.listenedAt));
  const isSoundingRef = useRef(false);
  // Starts at the opening sentence, so just opening a book (or reopening it) doesn't save a position.
  const lastSentRef = useRef({ sentenceId: currentSentenceId, listened: document.listenedAt !== null, isRefused: false });
  /** Heard again since the last save: the same place needs its new time. */
  const isTimeOldRef = useRef(false);
  const isForgottenRef = useRef(false);

  useEffect(() => {
    if (!isSounding) return;
    isSoundingRef.current = true;
    heardAtRef.current = Date.now();
    isTimeOldRef.current = true;
    return () => {
      isSoundingRef.current = false;
      heardAtRef.current = Date.now();
    };
  }, [isSounding]);

  const [problem, setProblem] = useState<string | null>(null);
  const isToldRef = useRef(false);
  const tellOnce = useCallback((cause: unknown) => {
    console.warn('Could not save reading position', cause);
    const text = placeNotSavedText(toAppError(cause));
    if (text === null || isToldRef.current) return;
    isToldRef.current = true;
    setProblem(text);
  }, []);

  const hasMoved = useCallback(() => {
    const last = lastSentRef.current;
    return !isForgottenRef.current && currentRef.current !== null && (currentRef.current !== last.sentenceId || (heardAtRef.current !== null) !== last.listened);
  }, []);

  const send = useCallback((): Promise<void> => {
    const sentenceId = currentRef.current;
    if (sentenceId === null || isForgottenRef.current) return Promise.resolve();
    const sent = { sentenceId, listened: heardAtRef.current !== null, isRefused: false };
    lastSentRef.current = sent;
    isTimeOldRef.current = false;
    return track(api.saveReadingPosition(id, sentenceId, sent.listened).then(() => {
      isToldRef.current = false;
      setProblem(null);
    }, (cause: unknown) => {
      sent.isRefused = true;
      tellOnce(cause);
    }));
  }, [id, tellOnce]);

  const save = useCallback(() => (hasMoved() || lastSentRef.current.isRefused || isTimeOldRef.current ? send() : Promise.resolve()), [hasMoved, send]);

  const isKeepingUpRef = useRef(false);
  /** Sends the place, and what came after it meanwhile. The next one waits until the last has arrived, so an older place never comes after it. */
  const keepUp = useCallback(async () => {
    if (isKeepingUpRef.current) return;
    isKeepingUpRef.current = true;
    while (hasMoved()) await Promise.all([send(), wait(POSITION_SAVE_INTERVAL_MS)]);
    isKeepingUpRef.current = false;
  }, [hasMoved, send]);

  useEffect(() => {
    void keepUp();
  }, [currentSentenceId, keepUp]);

  useEffect(() => {
    window.addEventListener('pagehide', save);
    return () => {
      window.removeEventListener('pagehide', save);
      void save();
    };
  }, [save]);

  const forget = useCallback(() => {
    isForgottenRef.current = true;
  }, []);
  const heardAt = useCallback(() => (isSoundingRef.current ? Date.now() : heardAtRef.current), []);
  const movedInSilence = useCallback(() => {
    heardAtRef.current = null;
    isTimeOldRef.current = false;
  }, []);

  const dismissProblem = useCallback(() => setProblem(null), []);

  return { save, forget, heardAt, movedInSilence, problem, dismissProblem };
};
