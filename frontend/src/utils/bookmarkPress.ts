import type { SignState } from './bookmarkText';

/** `save`: a new bookmark, the reading goes on. The others are about the card of a bookmark that is there. */
export type PressAnswer = 'save' | 'read' | 'write' | 'close';

/** One rule for the sign, the key B and the "Bookmark" button: a press never deletes anything. */
export const pressAnswer = (state: SignState, isCardOpen: boolean): PressAnswer => {
  if (isCardOpen) return 'close';
  if (state === 'empty') return 'save';
  return state === 'noted' ? 'read' : 'write';
};
