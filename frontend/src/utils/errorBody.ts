import type { DiskSpace, ErrorBody } from '../types/errors';

const readDiskSpace = (error: object): DiskSpace | null => {
  if (!('neededBytes' in error) || !('freeBytes' in error)) return null;
  const { neededBytes, freeBytes } = error;
  return typeof neededBytes === 'number' && typeof freeBytes === 'number' ? { neededBytes, freeBytes } : null;
};

/** The inner `{ name, code, message }` of an `{ error: … }` answer (with its sizes, if any), or null if it has another shape. */
export const readErrorBody = (value: unknown): ErrorBody | null => {
  if (typeof value !== 'object' || value === null || !('error' in value)) return null;
  const inner: unknown = value.error;
  if (typeof inner !== 'object' || inner === null || !('name' in inner) || !('code' in inner) || !('message' in inner)) return null;
  const { name, code, message } = inner;
  return typeof name === 'string' && typeof code === 'number' && typeof message === 'string' ? { name, code, message, diskSpace: readDiskSpace(inner) } : null;
};
