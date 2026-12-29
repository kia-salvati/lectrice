import type { ImportResult, ListResponse, PageRequest } from '../types/api';
import type { DamagedBook, DocumentId, DocumentOverview, DocumentSummary, OpenedDocument } from '../types/document';
import { serializeFormData } from '../utils/multipart';
import { requestCancellable, requestJson, requestVoid } from './client';

export const listDocuments = (page: PageRequest, signal?: AbortSignal): Promise<ListResponse<DocumentSummary>> => {
  const query = new URLSearchParams({ limit: String(page.limit), offset: String(page.offset) });
  return requestJson<ListResponse<DocumentSummary>>(`/documents?${query}`, { signal });
};

export const findDocuments = (query: string, page: PageRequest, signal?: AbortSignal): Promise<ListResponse<DocumentSummary>> => requestCancellable<ListResponse<DocumentSummary>>('/documents/find', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ query, ...page }),
}, signal);

export const listDamagedBooks = async (signal?: AbortSignal): Promise<DamagedBook[]> => (await requestJson<{ items: DamagedBook[] }>('/documents/damaged', { signal })).items;

export const importPdf = async (file: File, signal?: AbortSignal): Promise<ImportResult> => {
  const form = new FormData();
  form.append('file', file);
  const { body, contentType } = await serializeFormData(form);
  return requestCancellable<ImportResult>('/documents', { method: 'POST', headers: { 'Content-Type': contentType }, body }, signal);
};

export const getDocument = (id: DocumentId, signal?: AbortSignal): Promise<OpenedDocument> => requestCancellable<OpenedDocument>(`/documents/${encodeURIComponent(id)}`, {}, signal);

export const getDocumentSummary = (id: DocumentId, signal?: AbortSignal): Promise<DocumentOverview> => requestJson<DocumentOverview>(`/documents/${encodeURIComponent(id)}/summary`, { signal });

export const renameDocument = (id: DocumentId, title: string | null): Promise<DocumentSummary> => requestJson<DocumentSummary>(`/documents/${encodeURIComponent(id)}/title`, {
  method: 'PUT',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ title }),
});

export const saveReadingPosition = (id: DocumentId, sentenceId: number, listened: boolean): Promise<void> => requestVoid(`/documents/${encodeURIComponent(id)}/position`, {
  method: 'PUT',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ sentenceId, listened }),
});
