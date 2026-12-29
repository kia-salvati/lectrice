import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { hasErrorName, isAbortError, toAppError } from '../api/errors';
import type { AppError } from '../api/errors';
import { EXPORT_FORMATS, EXPORT_POLL_INTERVAL_MS, EXPORT_POLL_MAX_MS } from '../config/constants';
import type { AudioExport, ExportFormat } from '../types/api';
import type { DocumentId, ReadAloud } from '../types/document';
import { isInProgress } from '../utils/exportStatus';
import { pollDelay } from '../utils/poll';
import type { PauseStyle } from '../utils/timeLeft';

export interface AudioExportState {
  /** The latest known job, or null before the first export in this session. */
  job: AudioExport | null;
  isStarting: boolean;
  /** A request failed (list, start, pause, resume or cancel). The job's own `failed` status is separate; engine failures go to onEngineUnavailable instead. */
  error: AppError | null;
  /** Set only when the job is done. */
  fileUrl: string | null;
  /** The format the next export will use (what will be submitted, so it lives here, not in the view). */
  format: ExportFormat;
  setFormat: (format: ExportFormat) => void;
  start: (voiceId: string, readAloud: ReadAloud, pauses: PauseStyle) => void;
  pause: () => void;
  /** Continues this job, whatever paused it, with the voice it was started with. */
  resume: () => void;
  cancel: () => void;
}

/**
 * The document's latest whole-book export. Loaded on open (GET …/exports, newest first), so a running or finished export survives closing the reader,
 * and again for another `engineVersion`: the desktop pauses exports while it changes the voice model.
 */
export const useAudioExport = (documentId: DocumentId, engineVersion: string | null, onEngineUnavailable: () => void): AudioExportState => {
  const [job, setJob] = useState<AudioExport | null>(null);
  const [isStarting, setIsStarting] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [format, setFormat] = useState<ExportFormat>(EXPORT_FORMATS[0]);
  const [pollFailures, setPollFailures] = useState(0);

  const engineUnavailableRef = useRef(onEngineUnavailable);
  useEffect(() => {
    engineUnavailableRef.current = onEngineUnavailable;
  });

  // One failure path for every request. An engine-down answer is the engine's news, shown once by its banner
  // and the disabled start button, so it never becomes a second message in the panel.
  const fail = useCallback((cause: unknown) => {
    if (isAbortError(cause)) return;
    if (hasErrorName(cause, 'SpeechEngineUnavailable')) {
      engineUnavailableRef.current();
      return;
    }
    setError(toAppError(cause));
  }, []);

  // Pick up the newest existing export, unless one was started in the meantime.
  useEffect(() => {
    const controller = new AbortController();
    api.listExports(documentId, controller.signal).then((items) => {
      const latest = items[0];
      if (latest) setJob((current) => (current === null || current.id === latest.id ? latest : current));
    }).catch(fail);
    return () => controller.abort();
  }, [documentId, engineVersion, fail]);

  const start = useCallback((voiceId: string, readAloud: ReadAloud, pauses: PauseStyle) => {
    setIsStarting(true);
    setError(null);
    api.startExport(documentId, { voiceId, format, readAloud, pauses })
      .then(setJob)
      .catch(fail)
      .finally(() => setIsStarting(false));
  }, [documentId, format, fail]);

  const jobId = job?.id ?? null;
  const inProgress = job !== null && isInProgress(job);

  // A failed poll is tried again later rather than shown: the export itself goes on in the backend.
  useEffect(() => {
    if (jobId === null || !inProgress) return;
    const controller = new AbortController();
    const timer = setTimeout(() => {
      api.getExport(jobId, controller.signal).then((next) => {
        setPollFailures(0);
        setJob(next);
      }).catch((cause: unknown) => {
        if (isAbortError(cause)) return;
        if (hasErrorName(cause, 'SpeechEngineUnavailable')) engineUnavailableRef.current();
        else console.warn('Export poll failed; trying again', cause);
        setPollFailures((count) => count + 1);
      });
    }, pollDelay(pollFailures, EXPORT_POLL_INTERVAL_MS, EXPORT_POLL_MAX_MS));
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [jobId, inProgress, job, pollFailures]);

  const change = useCallback((request: (exportId: string) => Promise<AudioExport>) => {
    if (jobId === null) return;
    setError(null);
    request(jobId).then(setJob).catch(fail);
  }, [jobId, fail]);
  const pause = useCallback(() => change((id) => api.pauseExport(id)), [change]);
  const resume = useCallback(() => change((id) => api.resumeExport(id)), [change]);
  const cancel = useCallback(() => change((id) => api.cancelExport(id).then(() => api.getExport(id))), [change]);

  const fileUrl = job?.status === 'done' ? api.exportFileUrl(job.id) : null;

  return { job, isStarting, error, fileUrl, format, setFormat, start, pause, resume, cancel };
};
