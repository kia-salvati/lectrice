/** Longer than the page needs for one key, also on a slow computer. */
const QUIET_MS = 200;
/** Somebody may go on typing. The shell waits 2 s for the whole answer. */
const LIMIT_MS = 1000;
/** An input method or a paste gives no key. */
const TYPING_EVENTS = ['keydown', 'input'] as const;

/**
 * The web view hands the keys to the page one by one, and the shell's question whether the window may close overtakes them: letters typed
 * before the click on X can arrive after it. Resolves once nothing has been typed for a moment.
 */
export const keysArrived = (): Promise<void> => new Promise((resolve) => {
  const end = () => {
    clearTimeout(quiet);
    clearTimeout(limit);
    TYPING_EVENTS.forEach((type) => window.removeEventListener(type, wait, true));
    resolve();
  };
  const wait = () => {
    clearTimeout(quiet);
    quiet = setTimeout(end, QUIET_MS);
  };
  const limit = setTimeout(end, LIMIT_MS);
  let quiet = setTimeout(end, QUIET_MS);
  TYPING_EVENTS.forEach((type) => window.addEventListener(type, wait, true));
});
