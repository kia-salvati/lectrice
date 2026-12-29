import type { SpeechEngine } from '../hooks/useSpeechEngine';
import type { Speech } from './useSpeech';

/** Nothing can be heard, and Play can't bring a voice either: there is none on this computer, or the server has lost it. */
export const cannotSpeak = ({ state, isComing, bring }: SpeechEngine): boolean => (state === 'failed' || state === 'unreachable') && !isComing && bring === null;

/** Null while nothing can be heard. */
export const voiceThatReads = ({ engine, voices }: Speech): string | null => (engine.state === 'ready' ? voices.selectedVoiceId : null);
