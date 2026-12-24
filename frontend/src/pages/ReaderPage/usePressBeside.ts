import { useRef } from 'react';

/** The card itself, the signs (they open and close cards by their own rule) and messages with buttons of their own. */
const NOT_BESIDE = '[data-note-card], [data-bookmark-of], [role="alert"]';

const isBeside = (target: EventTarget): boolean => target instanceof Element && target.closest(NOT_BESIDE) === null;

/**
 * A press on the text beside an open card closes the card and does nothing else: nobody wants to land somewhere else in the book by it.
 * For the element around the text. Selecting text, in the card or beside it (to copy it into the note), is no such press.
 */
export const usePressBeside = (isCardOpen: boolean, onPress: () => void) => {
  const beganBesideRef = useRef(false);
  return {
    onPointerDownCapture: (event: React.PointerEvent) => {
      beganBesideRef.current = isBeside(event.target);
    },
    onClickCapture: (event: React.MouseEvent) => {
      const isPress = isCardOpen && beganBesideRef.current && isBeside(event.target);
      beganBesideRef.current = false;
      if (!isPress) return;
      event.stopPropagation();
      if (!window.getSelection()?.toString()) onPress();
    },
  };
};
