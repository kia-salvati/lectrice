import { shortcutFor } from '../../config/shortcuts';
import { letterKeysSetting } from '../../hooks/settings';

/** Scrolls `container` so `element` sits in its middle. Instant: the panels open and jump without animation. */
export const centreIn = (container: HTMLElement, element: HTMLElement): void => {
  const box = container.getBoundingClientRect();
  const rect = element.getBoundingClientRect();
  container.scrollTop += rect.top - box.top - (box.height - rect.height) / 2;
};

/** Centres the element only if it has left the container's view. */
export const keepInView = (container: HTMLElement, element: HTMLElement): void => {
  const box = container.getBoundingClientRect();
  const rect = element.getBoundingClientRect();
  if (rect.top < box.top || rect.bottom > box.bottom) centreIn(container, element);
};

/** The line of the place found that the page shows, if the list has it. */
export const keepFoundInView = (container: HTMLElement): void => {
  const row = container.querySelector<HTMLElement>('[data-found-here]');
  if (row) keepInView(container, row);
};

/** The title button of a toc entry inside a panel, if it is rendered. */
export const findTitleButton = (container: HTMLElement, index: number): HTMLButtonElement | null => container.querySelector<HTMLButtonElement>(`[data-toc-index="${index}"]`);

/** The deepest entry of the path that is rendered (its ancestors are expanded), or null. */
export const findDeepestRendered = (container: HTMLElement, path: readonly number[]): HTMLButtonElement | null => {
  for (let k = path.length - 1; k >= 0; k -= 1) {
    const button = findTitleButton(container, path[k]);
    if (button) return button;
  }
  return null;
};

/** What ↑ ↓ Home End move between: the main button of every line (`data-panel-row`), bookmarks, chapters and found places alike. */
export const panelRows = (container: HTMLElement): HTMLButtonElement[] => Array.from(container.querySelectorAll<HTMLButtonElement>('[data-panel-row]'));

/** The main button of the line (`data-panel-line`) something happened in: itself, or a smaller button beside it. */
export const rowOf = (target: EventTarget | null): HTMLButtonElement | null => (target instanceof Element ? target.closest('[data-panel-line]')?.querySelector<HTMLButtonElement>('[data-panel-row]') ?? null : null);

/** Into the list, from the field above it. */
export const focusList = (container: HTMLElement | null): void => {
  if (container !== null) panelRows(container)[0]?.focus();
};

/** Moves the focus for ↑ ↓ Home End and says whether it did. ↑ on the first line goes to the field above the list. */
export const moveBetweenRows = (event: React.KeyboardEvent, container: HTMLElement, field: HTMLElement | null): boolean => {
  const row = rowOf(event.target);
  if (row === null) return false;
  const rows = panelRows(container);
  const at = rows.indexOf(row);
  switch (event.key) {
    case 'ArrowDown': rows[at + 1]?.focus(); return true;
    case 'ArrowUp': (rows[at - 1] ?? field)?.focus(); return true;
    case 'Home': rows[0]?.focus(); return true;
    case 'End': rows[rows.length - 1]?.focus(); return true;
    default: return false;
  }
};

/** The key that opened the panel closes it, too. */
export const isChaptersKey = (event: React.KeyboardEvent): boolean => shortcutFor(event, letterKeysSetting.get() === 'on') === 'toggleChapters';
