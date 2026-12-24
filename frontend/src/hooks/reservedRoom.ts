import { useSyncExternalStore } from 'react';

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
/** The Back button above the pill: a toast there sits higher. */
export const roomAbovePill = createReservedRoom();
/** A toast at the top of the window: the ⋯ panel ends below it. */
export const roomAtTop = createReservedRoom();

export const useReservedRoom = (room: ReservedRoom): number => useSyncExternalStore(room.subscribe, room.get);
