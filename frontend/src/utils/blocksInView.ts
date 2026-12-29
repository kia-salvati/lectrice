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

/** The sections of the text (`TextSection`) that are built already: the others stand empty in the page. */
const builtSections = (page: ParentNode): HTMLElement[] => Array.from(page.querySelectorAll<HTMLElement>('[data-text-section]')).filter(({ firstChild }) => firstChild !== null);

/** The first block of the text that ends below this height in the window. */
export const firstTextBlockBelow = (page: ParentNode, height: number): Element | undefined => {
  const sections = builtSections(page);
  const blocks = sections[firstBlockBelow(sections, height)]?.children;
  return blocks?.[firstBlockBelow(blocks, height)];
};

/** The blocks of the text between two heights in the window. */
export const textBlocksBetween = (page: ParentNode, top: number, bottom: number): Element[] => {
  const sections = builtSections(page);
  return sections.slice(...blocksBetween(sections, top, bottom)).flatMap(({ children }) => Array.from(children).slice(...blocksBetween(children, top, bottom)));
};
