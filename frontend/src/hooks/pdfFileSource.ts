import { api } from '../api';
import { ClientError } from '../api/errors';
import { MAX_UPLOAD_BYTES } from '../config/constants';
import { PDF_HEADER_BYTES, checkPdfFile, hasPdfHeader } from '../utils/pdfFile';
import type { ImportSource } from './importQueue';

/** A file the browser handed over: dropped on the window or picked in the dialog. */
export const pdfFileSource = (file: File): ImportSource => ({
  name: file.name,
  load: async (signal) => {
    const problem = checkPdfFile(file, MAX_UPLOAD_BYTES);
    if (problem) throw new ClientError(problem);
    // A file can wait for minutes before its turn, so it may be gone by now.
    const start = await file.slice(0, PDF_HEADER_BYTES).text().catch((cause: unknown) => { throw new ClientError('FileGone', { cause }); });
    signal.throwIfAborted();
    if (!hasPdfHeader(start)) throw new ClientError('FileNotPdf');
    const { document } = await api.importPdf(file, signal);
    return document.id;
  },
});
