import { getSentenceAudio, stopReadAhead } from './audio';
import { cancelRequest } from './client';
import type { LectriceApi } from './contract';
import { listCorrections, switchCorrection } from './corrections';
import { findDocuments, getDocument, getDocumentSummary, importPdf, listDamagedBooks, listDocuments, renameDocument, saveReadingPosition } from './documents';
import { cancelExport, exportFileUrl, getExport, listExports, pauseExport, resumeExport, startExport } from './exports';
import { getHealth } from './health';
import { getDocumentImage, getPageImage } from './images';
import { deleteBookmark, listBookmarks, searchDocument, setBookmark } from './places';
import { getVoiceSample, listVoices } from './voices';

const httpApi: LectriceApi = { cancelRequest, getHealth, listVoices, getVoiceSample, listDocuments, findDocuments, listDamagedBooks, importPdf, getDocument, getDocumentSummary, renameDocument, saveReadingPosition, searchDocument, listBookmarks, setBookmark, deleteBookmark, getDocumentImage, getPageImage, getSentenceAudio, stopReadAhead, listCorrections, switchCorrection, startExport, listExports, getExport, pauseExport, resumeExport, cancelExport, exportFileUrl };

// Vite replaces VITE_API_MODE at build time, so an http build drops the mock and its sample book.
const loadApi = async (): Promise<LectriceApi> => {
  const mode = import.meta.env.VITE_API_MODE;
  if (mode === 'mock') return (await import('./mock')).mockApi;
  if (mode === 'http') return httpApi;
  throw new Error(`VITE_API_MODE must be "mock" or "http", got "${mode ?? ''}"`);
};

export const api: LectriceApi = await loadApi();
