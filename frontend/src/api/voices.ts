import type { VoiceList } from '../types/api';
import { requestCancellableBlob, requestJson } from './client';
import type { VoiceSampleRequest } from './contract';

export const listVoices = (signal?: AbortSignal): Promise<VoiceList> => requestJson<VoiceList>('/voices', { signal });

export const getVoiceSample = ({ voiceId, pauses }: VoiceSampleRequest, signal?: AbortSignal): Promise<Blob> => requestCancellableBlob(`/voices/${encodeURIComponent(voiceId)}/sample${pauses ? `?pauses=${pauses}` : ''}`, {}, signal);
