import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { startedInside } from '../../utils/events';

/** One press on the text waits so long for a second one: a double-click selects a word. */
export const SECOND_PRESS_MS = 250;

/** A sentence that looks as if it were read already. */
export interface MarkedSentence { sentenceId: number; blockIndex: number; }

interface Args<Request, Before> {
  /** Moves the voice. Answers what `takeBack` needs. */
  go: (request: Request) => Before;
  /** The second press came later than `SECOND_PRESS_MS`, and was a double-click for the system all the same. */
  takeBack: (before: Before) => void;
  /** Where the book on the screen is. The mark of a press goes when the voice has arrived there. */
  placeId: number | null;
}

export interface TextPress<Request> {
  /** From the press on until the voice has arrived there. */
  marked: MarkedSentence | null;
  /** The voice is on its way to `marked`: no second press came. */
  isSettled: boolean;
  press: (request: Request, marked: MarkedSentence) => void;
  /** The mouse button goes down in the text, for the how manieth time in a row. */
  began: (clickCount: number) => void;
}

interface Pressed {
  marked: MarkedSentence;
  /** The place that is left; undefined while a second press may come. */
  from?: number | null;
}

/** In the text, where it is a press of its own or the second one of a double-click. */
const isPressOnText = (event: Event): boolean => event.type === 'mousedown' && startedInside(event, '[data-text-section]') && !startedInside(event, 'button');

/**
 * A press on a sentence: it is marked at once, and the voice moves when no second press comes. Whatever else the reader does meanwhile
 * (a key, the wheel, another button) comes after it, so it doesn't wait any longer then.
 */
export const useTextPress = <Request, Before>({ go, takeBack, placeId }: Args<Request, Before>): TextPress<Request> => {
  const [pressed, setPressed] = useState<Pressed | null>(null);
  const waitingRef = useRef<Request | null>(null);
  const beforeRef = useRef<{ before: Before } | null>(null);
  const latestRef = useRef({ go, takeBack, placeId });
  useLayoutEffect(() => {
    latestRef.current = { go, takeBack, placeId };
  });

  const settle = useCallback(() => {
    const request = waitingRef.current;
    if (request === null) return;
    waitingRef.current = null;
    const from = latestRef.current.placeId;
    setPressed((last) => last && { ...last, from });
    beforeRef.current = { before: latestRef.current.go(request) };
  }, []);

  const press = useCallback((request: Request, marked: MarkedSentence) => {
    waitingRef.current = request;
    beforeRef.current = null;
    setPressed({ marked });
  }, []);

  const began = useCallback((clickCount: number) => {
    if (clickCount > 1 && waitingRef.current !== null) {
      waitingRef.current = null;
      setPressed(null);
    } else if (clickCount > 1 && beforeRef.current !== null) {
      latestRef.current.takeBack(beforeRef.current.before);
    }
    beforeRef.current = null;
  }, []);

  if (pressed?.from !== undefined && placeId !== pressed.from) setPressed(null);

  const isWaiting = pressed !== null && pressed.from === undefined;
  useEffect(() => {
    if (!isWaiting) return;
    const timer = setTimeout(settle, SECOND_PRESS_MS);
    const settleBefore = (event: Event) => {
      if (!isPressOnText(event)) flushSync(settle);
    };
    const events = ['keydown', 'wheel', 'touchmove', 'mousedown'];
    events.forEach((name) => window.addEventListener(name, settleBefore, { capture: true, passive: true }));
    return () => {
      clearTimeout(timer);
      events.forEach((name) => window.removeEventListener(name, settleBefore, { capture: true }));
    };
  }, [pressed, isWaiting, settle]);
  // The reader leaves the book with a press that still waits.
  useEffect(() => settle, [settle]);

  return { marked: pressed?.marked ?? null, isSettled: pressed !== null && !isWaiting, press, began };
};
