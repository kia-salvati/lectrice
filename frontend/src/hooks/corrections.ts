import { useEffect, useSyncExternalStore } from 'react';
import { api } from '../api';
import { toAppError } from '../api/errors';
import type { Correction } from '../types/correction';

export interface CorrectionsState {
  /** Null until the list has come once. The switches stand as they were pressed last. */
  items: readonly Correction[] | null;
  hasFailed: boolean;
  /** A switch that went back, and why. */
  refused: { id: string; message: string } | null;
  /** Another number: the same request for a sentence may bring other words now. */
  version: number;
}

let state: CorrectionsState = { items: null, hasFailed: false, refused: null, version: 0 };
const listeners = new Set<() => void>();
/** How the server has the switches. */
let kept: ReadonlyMap<string, boolean> = new Map();
/** Entries a change is under way for. */
const busy = new Set<string>();
/** Only the list that was asked for last counts. */
let lastAsked = 0;
let isLoading = false;

const change = (next: Partial<CorrectionsState>): void => {
  state = { ...state, ...next };
  listeners.forEach((listener) => listener());
};
const wordsChanged = (): void => change({ version: state.version + 1 });

const isOn = (id: string): boolean | undefined => state.items?.find((item) => item.id === id)?.on;
const show = (id: string, on: boolean): void => change({ items: state.items?.map((item) => (item.id === id ? { ...item, on } : item)) ?? null });

const keep = (id: string, on: boolean): void => {
  if (kept.get(id) === on) return;
  kept = new Map(kept).set(id, on);
  wordsChanged();
};

/** Asks for the list. Whoever comes back to it sees the old one until the new one is there. */
export const loadCorrections = async (): Promise<void> => {
  lastAsked += 1;
  const asked = lastAsked;
  isLoading = true;
  change({ hasFailed: false });
  try {
    const items = await api.listCorrections();
    if (asked !== lastAsked) return;
    const isChanged = items.some(({ id, on }) => kept.has(id) && !busy.has(id) && kept.get(id) !== on);
    kept = new Map(items.map(({ id, on }) => [id, busy.has(id) ? kept.get(id) ?? on : on]));
    change({ items: items.map((item) => (busy.has(item.id) ? { ...item, on: isOn(item.id) ?? item.on } : item)) });
    if (isChanged) wordsChanged();
  } catch (cause) {
    if (asked !== lastAsked) return;
    console.error('The list of corrections could not be read', toAppError(cause).name);
    change({ hasFailed: true });
  } finally {
    if (asked === lastAsked) isLoading = false;
  }
};

/** One change at a time for each entry, and the last press counts: quick presses never overtake each other. */
const send = async (id: string): Promise<void> => {
  let isRefused = false;
  busy.add(id);
  try {
    for (let wanted = isOn(id); wanted !== undefined && wanted !== kept.get(id); wanted = isOn(id)) {
      keep(id, (await api.switchCorrection(id, wanted)).on);
      // The list that is on its way may be from before.
      if (isLoading) void loadCorrections();
    }
  } catch (cause) {
    isRefused = true;
    const { name, message } = toAppError(cause);
    console.error('A correction could not be switched', name);
    const before = kept.get(id);
    if (before !== undefined && before !== isOn(id)) {
      show(id, before);
      change({ refused: { id, message } });
    }
  } finally {
    busy.delete(id);
  }
  // It may be done all the same when only the answer got lost, or the entry may be gone.
  if (isRefused) void loadCorrections();
};

/** It shows at once, counts from the next sentence that is asked for, and goes back if the server refuses. */
export const switchCorrection = (id: string, on: boolean): void => {
  change({ refused: null });
  show(id, on);
  if (!busy.has(id)) void send(id);
};

/** A restored backup may have switched some, also while nobody has seen the list yet. */
export const correctionsRestored = (): void => {
  wordsChanged();
  if (state.items !== null) void loadCorrections();
};

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

export const useCorrectionsVersion = (): number => useSyncExternalStore(subscribe, () => state.version);

/** The list, read again each time its page is shown. */
export const useCorrections = (): CorrectionsState => {
  useEffect(() => {
    void loadCorrections();
    return () => change({ refused: null });
  }, []);
  return useSyncExternalStore(subscribe, () => state);
};
