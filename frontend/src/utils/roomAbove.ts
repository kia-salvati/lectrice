import { holdPlace } from './keepPlace.ts';

/**
 * Room above the text of the open book, so that its first lines can stand below something that hangs over it: a page doesn't scroll further
 * up than its start. What is in view stays where it is.
 */
export const setRoomAbove = (article: HTMLElement, px: number): void => {
  const margin = px === 0 ? '' : `${px}px`;
  if (article.style.marginTop === margin) return;
  const putBack = holdPlace();
  article.style.marginTop = margin;
  putBack();
};

export const openArticle = (): HTMLElement | null => document.querySelector('[data-text-width]')?.closest('article') ?? null;
