import { useLayoutEffect, useSyncExternalStore } from 'react';

/**
 * `question`: somebody is asked or fills something in, and is not to be taken away from it. `notice`: it only covers what is there, like a page
 * of the PDF. `sheet`: the chapters stand where messages above the pill would be, and cover nothing else.
 */
export type OpenDialogKind = 'question' | 'notice' | 'sheet';

const open: Record<OpenDialogKind, number> = { question: 0, notice: 0, sheet: 0 };
const listeners = new Set<() => void>();

const count = (kind: OpenDialogKind, by: 1 | -1): void => {
  open[kind] += by;
  listeners.forEach((listener) => listener());
};

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

/** The dialog of the calling component is open. Null: it covers nothing that matters here, as the settings. */
export const useOpenDialog = (kind: OpenDialogKind | null): void => {
  useLayoutEffect(() => {
    if (kind === null) return;
    count(kind, 1);
    return () => count(kind, -1);
  }, [kind]);
};

export const useIsAsked = (): boolean => useSyncExternalStore(subscribe, () => open.question > 0);
/** What stands on the page or in the settings can't be pressed now, and may be hidden. */
export const useIsCovered = (): boolean => useSyncExternalStore(subscribe, () => open.question + open.notice > 0);
/** The same for what stands above the pill. */
export const useIsPillCovered = (): boolean => useSyncExternalStore(subscribe, () => open.question + open.notice + open.sheet > 0);
