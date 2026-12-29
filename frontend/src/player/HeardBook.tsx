import { useEffect, useLayoutEffect, useRef } from 'react';
import { api } from '../api';
import { isAbortError, toAppError } from '../api/errors';
import { usePlayback } from '../hooks/usePlayback';
import { useShortcuts } from '../hooks/useShortcuts';
import { readAgain } from './bringBackHeardBook';
import { isHeldBy } from './holds';
import { booksAtHand, dropComing, renameBook, sleepClock, tellMessage, tellPlayback, togglePlay, usePlayer } from './playerStore';
import type { HeardBookInPlayer } from './playerStore';
import { useNews } from './useNews';
import type { Speech } from './useSpeech';

interface HeardBookProps {
  speech: Speech;
  /** Another number: books may have other names now. */
  namesVersion?: number;
}

const HeardBookPlayback = ({ heard: { key, document, start, isFinished }, speech: { engine, voices } }: { heard: HeardBookInPlayer; speech: Speech }) => {
  const playback = usePlayback({
    document,
    isFinished,
    voiceId: voices.selectedVoiceId,
    canPlay: engine.state === 'ready',
    isVoiceComing: engine.isComing || (engine.state === 'ready' && voices.isComing),
    // Lost, or there is one and nobody could read its list of voices.
    bringVoice: engine.state === 'ready' && voices.status === 'failed' ? voices.retry : engine.bring,
    sleepClock,
    onEngineUnavailable: engine.markUnavailable,
    onVoiceUnknown: voices.markUnknown,
    onBookOutdated: () => readAgain(document.id),
    onSentenceLeftOut: () => tellMessage('sentenceLeftOut'),
    // The one that is read can be paused while another is on its way. With Play it is this one that is wanted.
    onPlayPressed: dropComing,
  });
  // Drawn in the same frame by whoever shows it.
  useLayoutEffect(() => tellPlayback(key, playback));

  // It was asked for to be heard. Once, and at once: the playback itself waits for a voice that isn't there yet, and is in use from now on.
  const isToStartRef = useRef(start !== null);
  useEffect(() => {
    if (start === null || !isToStartRef.current) return;
    isToStartRef.current = false;
    if (start.sentenceId !== null) playback.moveTo({ kind: 'jump', sentenceId: start.sentenceId });
    const isHeld = start.waitsFor.some(isHeldBy);
    playback.begin(isHeld || start.isByItself);
    if (start.isByItself && !isHeld) playback.goOn();
  });
  return null;
};

const useNamesAgain = (version: number): void => {
  const readAtRef = useRef(version);
  useEffect(() => {
    if (version === readAtRef.current) return;
    readAtRef.current = version;
    const controller = new AbortController();
    for (const documentId of booksAtHand()) {
      api.getDocumentSummary(documentId, controller.signal).then(({ title }) => renameBook(documentId, title)).catch((cause: unknown) => {
        if (!isAbortError(cause)) console.warn('Reading the name again failed', toAppError(cause));
      });
    }
    return () => controller.abort();
  }, [version]);
};

/** The voice, its Space key and what it has to say. It draws nothing and stands once above the pages, so the book goes on whatever is on the screen. */
export const HeardBook = ({ speech, namesVersion = 0 }: HeardBookProps) => {
  const heard = usePlayer((player) => player.heard);
  useNamesAgain(namesVersion);
  useNews();
  useShortcuts({ togglePlay });
  return heard && <HeardBookPlayback key={heard.key} heard={heard} speech={speech} />;
};
