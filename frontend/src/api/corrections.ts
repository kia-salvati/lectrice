import type { Correction } from '../types/correction';
import { requestJson } from './client';

export const listCorrections = async (signal?: AbortSignal): Promise<Correction[]> => (await requestJson<{ items: Correction[] }>('/corrections', { signal })).items;

export const switchCorrection = (id: string, on: boolean): Promise<Correction> => requestJson<Correction>(`/corrections/${encodeURIComponent(id)}`, { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ on }) });
