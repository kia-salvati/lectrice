import type { DocumentId } from '../types/document';
import type { PageImageSize } from '../types/api';
import { requestBlob, requestCancellableBlob } from './client';

export const getDocumentImage = (documentId: DocumentId, imageId: string, signal?: AbortSignal): Promise<Blob> => requestBlob(`/documents/${encodeURIComponent(documentId)}/images/${encodeURIComponent(imageId)}`, { signal });

export const getPageImage = (documentId: DocumentId, pageIndex: number, size: PageImageSize, signal?: AbortSignal): Promise<Blob> => requestCancellableBlob(`/documents/${encodeURIComponent(documentId)}/pages/${pageIndex}/image?size=${size}`, {}, signal);
