import { foundPlaces } from '../../utils/foundPlaces';

/** Page numbers, buttons and labels stand between the text but aren't part of it. */
const isBookText = (node: Node): boolean => node.parentElement?.closest('button, [data-aside]') === null;

const textNodesOf = (block: Element): Text[] => {
  const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT, (node) => (isBookText(node) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT));
  const nodes: Text[] = [];
  while (walker.nextNode()) nodes.push(walker.currentNode as Text);
  return nodes;
};

/** Where the words stand in one block, also where they run from one sentence into the next. */
export const foundRanges = (block: Element, foldedQuery: string): Range[] => {
  const nodes = textNodesOf(block);
  return foundPlaces(nodes.map((node) => node.data), foldedQuery).map(({ first, last }) => {
    const range = document.createRange();
    range.setStart(nodes[first.piece], first.offset);
    range.setEnd(nodes[last.piece], last.offset + 1);
    return range;
  });
};
