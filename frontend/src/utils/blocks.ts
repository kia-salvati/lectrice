import type { Block, SkippedBlock } from '../types/document';

/** Code, tables and captions. A figure is `spoken: false` too, but it has nothing to read and no cue, so it is not one of these. */
export const isSkippedBlock = (block: Block): block is SkippedBlock => block.kind === 'code' || block.kind === 'table' || block.kind === 'caption';
