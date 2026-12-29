import type { VoiceFailure } from './audioErrors';

/** Why it is quiet, and what helps. */
export const voiceFailureText = ({ reason, detail }: VoiceFailure): string => {
  if (reason === 'noSound') return "Lectrice can't play sound: this computer's sound output doesn't work. Check the speakers or headphones.";
  return `${reason === 'voiceStopped' ? "The voice stopped: three sentences in a row couldn't be read." : 'The voice stopped.'} ${detail}`.trimEnd();
};
