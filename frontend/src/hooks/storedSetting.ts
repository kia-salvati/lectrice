import { useSyncExternalStore } from 'react';
import { readStored, writeStored } from '../utils/storage.ts';

/** One setting this browser keeps. It lives outside React, so a control in a dialog and the page behind it always show the same value. */
export interface StoredSetting<Value> {
  get: () => Value;
  set: (value: Value) => void;
  /** Calls `listener` after every change; answers with the way to stop. */
  subscribe: (listener: () => void) => () => void;
}

/**
 * `parse` turns whatever is stored (null: nothing yet; it may be old or broken) into a value that can be used, and `write`
 * turns a value into what is stored. Two values that are written alike are the same one.
 */
export const createStoredSetting = <Value>(key: string, parse: (stored: string | null) => Value, write: (value: Value) => string = String): StoredSetting<Value> => {
  let current: { value: Value } | null = null;
  const listeners = new Set<() => void>();
  const get = () => (current ??= { value: parse(readStored(key)) }).value;
  const set = (value: Value) => {
    const written = write(value);
    if (written === write(get())) return;
    current = { value };
    writeStored(key, written);
    listeners.forEach((listener) => listener());
  };
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };
  return { get, set, subscribe };
};

export const useStoredSetting = <Value,>(setting: StoredSetting<Value>): [Value, (value: Value) => void] => [useSyncExternalStore(setting.subscribe, setting.get), setting.set];
