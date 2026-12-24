/** A sign at the edge of the text: the middle of its line, in px from the top of its block, and whether its sentence is saved. */
export interface PlacedSign { middle: number; isSaved: boolean; }

/** Its place among the signs of its line, from 0, and the number of the last one there. */
export interface SignSlot { slot: number; last: number; }

/** The first line of a sentence is as high as its letters, which differ a little within one line. */
const SAME_LINE_PX = 4;

/** Signs that would lie on each other stand side by side: the saved ones keep their places in the order of the text, the empty one comes after them. */
export const signSlots = (signs: readonly PlacedSign[]): SignSlot[] => signs.map((sign, at) => {
  const inLine = signs.map((other, index) => ({ ...other, index })).filter((other) => Math.abs(other.middle - sign.middle) < SAME_LINE_PX);
  const inOrder = [...inLine.filter((other) => other.isSaved), ...inLine.filter((other) => !other.isSaved)];
  return { slot: inOrder.findIndex((other) => other.index === at), last: inOrder.length - 1 };
});
