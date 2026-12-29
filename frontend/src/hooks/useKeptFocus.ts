import { useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';

export interface KeptFocus {
  /** The button that gets the focus when the one that had it is gone. */
  mainRef: RefObject<HTMLButtonElement | null>;
  /** For whatever holds the buttons. */
  onFocus: () => void;
  onBlur: () => void;
}

/** Buttons that take each other's place: the focus stays among them. Another `buttons` is another set of them. */
export const useKeptFocus = (buttons: string): KeptFocus => {
  const mainRef = useRef<HTMLButtonElement>(null);
  const isAmongThemRef = useRef(false);

  // React hides the blur of a button that it takes away, so here it still counts as focused.
  useLayoutEffect(() => {
    if (isAmongThemRef.current && document.activeElement === document.body) mainRef.current?.focus({ preventScroll: true });
  }, [buttons]);

  return {
    mainRef,
    onFocus: () => {
      isAmongThemRef.current = true;
    },
    onBlur: () => {
      isAmongThemRef.current = false;
    },
  };
};
