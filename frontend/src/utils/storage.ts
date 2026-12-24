/** A small setting this browser (or the desktop app's page) keeps; null when there is none or storage is blocked. */
export const readStored = (key: string): string | null => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};

/** With storage blocked (a private window) the setting holds until the page closes. */
export const writeStored = (key: string, value: string): void => {
  try {
    localStorage.setItem(key, value);
  } catch {
    // The setting still works; it just isn't remembered.
  }
};
