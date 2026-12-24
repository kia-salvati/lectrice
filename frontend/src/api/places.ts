import type { Bookmark, SearchRequest, SearchResults } from '../types/api';
import type { DocumentId } from '../types/document';
import { requestCancellable, requestJson, requestVoid } from './client';

const JSON_HEADERS = { 'Content-Type': 'application/json' };

const bookmarksPath = (id: DocumentId): string => `/documents/${encodeURIComponent(id)}/bookmarks`;

/** A POST, so the words go in the body and never into an address. */
export const searchDocument = (id: DocumentId, request: SearchRequest, signal?: AbortSignal): Promise<SearchResults> => requestCancellable<SearchResults>(`/documents/${encodeURIComponent(id)}/search`, { method: 'POST', headers: JSON_HEADERS, body: JSON.stringify(request) }, signal);

export const listBookmarks = async (id: DocumentId, signal?: AbortSignal): Promise<Bookmark[]> => (await requestJson<{ items: Bookmark[] }>(bookmarksPath(id), { signal })).items;

export const setBookmark = (id: DocumentId, sentenceId: number, note: string | null, { outlivesPage } = { outlivesPage: false }): Promise<Bookmark> => requestJson<Bookmark>(`${bookmarksPath(id)}/${sentenceId}`, { method: 'PUT', headers: JSON_HEADERS, body: JSON.stringify({ note }), keepalive: outlivesPage });

export const deleteBookmark = (id: DocumentId, sentenceId: number): Promise<void> => requestVoid(`${bookmarksPath(id)}/${sentenceId}`, { method: 'DELETE' });
