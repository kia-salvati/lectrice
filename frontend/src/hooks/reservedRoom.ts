import { useLayoutEffect, useSyncExternalStore } from 'react';
import type { RefObject } from 'react';

/** Room in pixels that one floating part takes and another keeps free. */
export interface ReservedRoom {
  get: () => number;
  set: (px: number) => void;
  subscribe: (listener: () => void) => () => void;
}

/** Not a CSS variable on the page's root: a change of one has the browser look at the whole text again, half a second in a long book. */
const createReservedRoom = (): ReservedRoom => {
  let current = 0;
  const listeners = new Set<() => void>();
  return {
    get: () => current,
    set: (px) => {
      if (px === current) return;
      current = px;
      listeners.forEach((listener) => listener());
    },
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
};

/** The strip at the top of the reader: the sentence that is read stays below it. */
export const roomOfStrip = createReservedRoom();
/** From the window's upper edge to below the folded chapters sheet: a place found is shown below it. */
export const roomOfSheet = createReservedRoom();
/** The same of the panel for the look of the page, while it stands over the text and not beside it. */
export const roomOfLookPanel = createReservedRoom();
/** The Back button above the pill: a toast there sits higher. */
export const roomAbovePill = createReservedRoom();
/** The "Listen to …" button above the pill: the same. */
export const roomOfListenButton = createReservedRoom();
/** From the window's lower edge to just above the small player: a page keeps as much free at its end, so nothing stays covered. */
export const roomOfPlayer = createReservedRoom();
/** The same of the one inside the settings. While it is there, the player under the dialog isn't seen. */
export const roomOfPlayerInDialog = createReservedRoom();
/** A toast at the top of the window: the ⋯ panel ends below it. */
export const roomAtTop = createReservedRoom();

export const useReservedRoom = (room: ReservedRoom): number => useSyncExternalStore(room.subscribe, room.get);

/** This part takes that much room for as long as it is on the screen. `measure` is a function of the module, not a new one each time. */
export const useTakenRoom = (partRef: RefObject<HTMLElement | null>, room: ReservedRoom, measure: (part: HTMLElement) => number): void => {
  useLayoutEffect(() => {
    const part = partRef.current;
    if (!part) return;
    const take = () => room.set(measure(part));
    take();
    const sizes = new ResizeObserver(take);
    sizes.observe(part);
    return () => {
      sizes.disconnect();
      room.set(0);
    };
  }, [partRef, room, measure]);
};
