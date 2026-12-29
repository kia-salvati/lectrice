import { API_BASE_PATH } from '../config/env';
import { newRequestId } from '../utils/requestId';
import { toApiError } from './errorResponse';
import { ClientError, isAbortError } from './errors';

const REQUEST_ID_HEADER = 'X-Request-Id';

/** The only place that calls fetch. Throws ApiError (non-2xx), ClientError('NetworkError'), or re-throws AbortError untouched. */
const send = async (path: string, init: RequestInit = {}): Promise<Response> => {
  let response: Response;
  try {
    response = await fetch(`${API_BASE_PATH}${path}`, init);
  } catch (error) {
    if (isAbortError(error)) throw error;
    throw new ClientError('NetworkError', { cause: error });
  }
  if (!response.ok) throw await toApiError(response);
  return response;
};

export const requestJson = async <T>(path: string, init?: RequestInit): Promise<T> => {
  const response = await send(path, init);
  try {
    return (await response.json()) as T;
  } catch (error) {
    if (isAbortError(error)) throw error;
    throw new ClientError('UnexpectedResponse', { cause: error });
  }
};

export const requestBlob = async (path: string, init?: RequestInit): Promise<Blob> => (await send(path, init)).blob();

export const requestVoid = async (path: string, init?: RequestInit): Promise<void> => {
  await send(path, init);
};

/** Ends the work of the request with this id, and answers when nothing is left of it. */
export const cancelRequest = (requestId: string): Promise<void> => requestVoid(`/requests/${requestId}`, { method: 'DELETE' });

/**
 * A request whose work the server ends when `signal` aborts. The desktop's bridge can't see an aborted fetch, so the
 * cancel is a request of its own; the AbortError comes once it is answered, when nothing is left of the work.
 */
const cancellable = <T>(request: (path: string, init: RequestInit) => Promise<T>) => async (path: string, init: RequestInit, signal?: AbortSignal): Promise<T> => {
  const requestId = newRequestId();
  try {
    return await request(path, { ...init, headers: { ...init.headers, [REQUEST_ID_HEADER]: requestId }, signal });
  } catch (error) {
    if (isAbortError(error)) await cancelRequest(requestId).catch((cause: unknown) => console.warn('Cancelling failed', cause));
    throw error;
  }
};

export const requestCancellable = <T>(path: string, init: RequestInit, signal?: AbortSignal): Promise<T> => cancellable((to, options) => requestJson<T>(to, options))(path, init, signal);

export const requestCancellableBlob = cancellable(requestBlob);

export const requestCancellableBlobWithHeaders = cancellable(async (path, init) => {
  const response = await send(path, init);
  return { blob: await response.blob(), headers: response.headers };
});
