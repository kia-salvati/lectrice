export type VoiceGender = 'female' | 'male';

export type VoiceLanguage = 'en-US' | 'en-GB';

export interface Voice {
  id: string;
  /** Short display name: "Heart". */
  name: string;
  language: VoiceLanguage;
  gender: VoiceGender;
}

/** The voice that says its sample. Until the clip is there it is being made. */
export interface HeardSample { voiceId: string; isPlaying: boolean; }
