import type { FailedSwitch, MemoryShortage, VoiceTrouble, VoiceTroubleReason } from '../commands/types.ts';
import { formatMb } from './format.ts';

const memoryNeed = ({ neededBytes, availableBytes }: MemoryShortage): string => `needs about ${formatMb(neededBytes)} of memory, and only ${formatMb(availableBytes)} is available. Close some programs, then try again.`;

export const NO_VOICE_HEADING = 'Nothing on this computer can run the voice';

const REASON_TEXT: Record<VoiceTroubleReason, string> = {
  memory: 'There was too little free memory. Close some programs, then try again.',
  voiceFiles: 'A voice file is damaged. Download the voice again.',
  program: 'A part of Lectrice is missing or of another version. Install Lectrice again.',
  unknown: "Lectrice doesn't know why. Try again, or download the voice again.",
};

/** Under that heading: why, and what helps. */
export const voiceTroubleText = (trouble: VoiceTrouble | null): string => (trouble?.memory ? `The voice ${memoryNeed(trouble.memory)}` : REASON_TEXT[trouble?.reason ?? 'unknown']);

/** The same without a heading above it. */
export const noVoiceText = (trouble: VoiceTrouble | null): string => `${NO_VOICE_HEADING}. ${voiceTroubleText(trouble)}`;

/** Whether other files can help, and whether nothing else does. */
export const downloadHelps = (trouble: VoiceTrouble | null): 'no' | 'maybe' | 'first' => {
  const reason = trouble?.reason ?? 'unknown';
  if (reason === 'voiceFiles') return 'first';
  return reason === 'unknown' ? 'maybe' : 'no';
};

/** On the card of the model that was asked for; the voice used before goes on. */
export const switchFailedText = ({ memory }: Pick<FailedSwitch, 'memory'>): string => `${memory === null ? "This model couldn't start." : `This model couldn't start: it ${memoryNeed(memory)}`} The voice you had is still in use.`;
