import type { ApiErrorName, AppErrorName, ClientErrorName, DiskSpace } from '../types/errors';

const CLIENT_ERROR_MESSAGES: Record<ClientErrorName, string> = {
  NetworkError: "Can't reach the Lectrice server. Is it running?",
  UnexpectedResponse: 'The server sent an answer Lectrice did not understand.',
  FileNotPdf: 'This file is not a PDF.',
  FileEmpty: 'This file is empty.',
  FileTooLarge: 'This file is too large.',
  FileGone: 'This file is not there any more.',
  AudioPlaybackFailed: "This sentence's audio could not be played.",
  SoundOutputFailed: "The sound output doesn't work.",
};

/** A non-2xx answer from the backend, carrying the registry name, code and user-facing message. */
export class ApiError extends Error {
  override readonly name: ApiErrorName;
  readonly code: number;
  readonly status: number;
  /** Set when the work was refused for lack of room. */
  readonly diskSpace: DiskSpace | null;

  constructor(name: ApiErrorName, code: number, message: string, status: number, diskSpace: DiskSpace | null = null) {
    super(message);
    this.name = name;
    this.code = code;
    this.status = status;
    this.diskSpace = diskSpace;
  }
}

/** A failure detected in the browser (no server answer, bad file, playback failure). */
export class ClientError extends Error {
  override readonly name: ClientErrorName;

  constructor(name: ClientErrorName, options?: { cause?: unknown }) {
    super(CLIENT_ERROR_MESSAGES[name], options);
    this.name = name;
  }
}

export type AppError = ApiError | ClientError;

export const isAbortError = (error: unknown): boolean => error instanceof DOMException && error.name === 'AbortError';

export const hasErrorName = (error: unknown, name: AppErrorName): boolean => (error instanceof ApiError || error instanceof ClientError) && error.name === name;

/** Anything thrown that is not already an AppError becomes UnexpectedResponse, keeping the original as `cause`. */
export const toAppError = (error: unknown): AppError => (error instanceof ApiError || error instanceof ClientError) ? error : new ClientError('UnexpectedResponse', { cause: error });
