/**
 * Whether the event started inside an element matching `selector`. Reads the event's path, not `target.closest`:
 * a React handler earlier on the path may have unmounted the target (a chapters row after a drill), and a detached
 * node no longer knows its ancestors.
 */
export const startedInside = (event: Event, selector: string): boolean => event.composedPath().some((node) => node instanceof Element && node.matches(selector));

/**
 * Whether the focus was last moved with Tab rather than with the pointer, given one more event. A button that only has
 * the focus because it was clicked doesn't get the reader's Space.
 */
export const focusMovedByKeyboard = (before: boolean, event: { type: string; key?: string }): boolean => {
  if (event.type === 'pointerdown') return false;
  return before || (event.type === 'keydown' && event.key === 'Tab');
};
