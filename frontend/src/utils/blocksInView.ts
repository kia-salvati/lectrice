/** What the search below needs of a page's elements. */
export type Blocks = ArrayLike<Pick<Element, 'getBoundingClientRect'>>;

/** The first block that ends below this height in the window, or the number of blocks when none does. Blocks stand in reading order, so it is found by halving. */
export const firstBlockBelow = (blocks: Blocks, height: number): number => {
  let low = 0;
  let high = blocks.length;
  while (low < high) {
    const mid = (low + high) >> 1;
    if (blocks[mid].getBoundingClientRect().bottom > height) high = mid;
    else low = mid + 1;
  }
  return low;
};

/** The blocks between two heights in the window, as the first one and the one after the last. */
export const blocksBetween = (blocks: Blocks, top: number, bottom: number): [first: number, end: number] => {
  const first = firstBlockBelow(blocks, top);
  let end = first;
  while (end < blocks.length && blocks[end].getBoundingClientRect().top < bottom) end += 1;
  return [first, end];
};
