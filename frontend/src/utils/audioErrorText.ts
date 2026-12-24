import type { AppError } from '../api/errors';

/** Why it is quiet, and what helps. */
export const audioErrorText = (error: AppError): string => (error.name === 'SoundOutputFailed'
  ? "Lectrice can't play sound: this computer's sound output doesn't work. Check the speakers or headphones."
  : `Couldn't make audio for this sentence. ${error.message}`);
