import type { FailedSwitch, MemoryShortage } from '../commands/types.ts';
import { formatMb } from './format.ts';

const memoryNeed = ({ neededBytes, availableBytes }: MemoryShortage): string => `needs about ${formatMb(neededBytes)} of memory, and only ${formatMb(availableBytes)} is available. Close some programs, then try again.`;

const RETRY = 'Try again, or download it again.';

export const ENGINE_FAILED_HEADING = "The voice couldn't start";

/** Under that heading: what to do. Downloading it again helps only when memory wasn't the reason. */
export const engineFailedAdvice = (memory: MemoryShortage | null): string => (memory === null ? RETRY : `It ${memoryNeed(memory)}`);

/** The same without a heading above it. */
export const engineFailedText = (memory: MemoryShortage | null): string => `${ENGINE_FAILED_HEADING}${memory === null ? `. ${RETRY}` : `: it ${memoryNeed(memory)}`}`;

/** On the card of the model that was asked for; the voice used before goes on. */
export const switchFailedText = ({ memory }: Pick<FailedSwitch, 'memory'>): string => `${memory === null ? "This model couldn't start." : `This model couldn't start: it ${memoryNeed(memory)}`} The voice you had is still in use.`;
