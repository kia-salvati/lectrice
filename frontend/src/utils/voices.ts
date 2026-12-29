import type { VoiceList } from '../types/api';
import type { Voice, VoiceGender, VoiceLanguage } from '../types/voice';

export interface VoiceGroup { label: string; voices: Voice[]; }

const LANGUAGE_LABEL: Record<VoiceLanguage, string> = { 'en-US': 'American English', 'en-GB': 'British English' };
const REGION_SHORT: Record<VoiceLanguage, string> = { 'en-US': 'US', 'en-GB': 'UK' };
const GENDER_LABEL: Record<VoiceGender, string> = { female: 'female', male: 'male' };

/** Groups voices by language, keeping the server's order inside each group and the order languages first appear. */
export const groupVoices = (voices: readonly Voice[]): VoiceGroup[] => {
  const groups = new Map<VoiceLanguage, Voice[]>();
  for (const voice of voices) groups.set(voice.language, [...(groups.get(voice.language) ?? []), voice]);
  return [...groups].map(([language, members]) => ({ label: LANGUAGE_LABEL[language], voices: members }));
};

/** The voice the user picked last, or the default while there is none or the current model doesn't have it. */
export const voiceToUse = ({ voices, defaultVoiceId }: VoiceList, pickedVoiceId: string | null): string =>
  (voices.some((voice) => voice.id === pickedVoiceId) ? pickedVoiceId : null) ?? defaultVoiceId;

export const genderText = (voice: Voice): string => GENDER_LABEL[voice.gender];

/** "Heart (US, female)" */
export const formatVoiceOption = (voice: Voice): string => `${voice.name} (${REGION_SHORT[voice.language]}, ${GENDER_LABEL[voice.gender]})`;
