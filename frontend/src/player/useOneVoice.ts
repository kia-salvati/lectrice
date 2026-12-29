import { useEffect, useRef } from 'react';
import { useIsListening } from './playerStore';
import { useReadingWaits } from './useReadingWaits';

/** A voice sample and a book are never heard together: the book waits for the sample, and Play in the meantime ends the sample. */
export const useOneVoice = (isSampleOn: boolean, stopSample: () => void): void => {
  const isListening = useIsListening();
  const wasListeningRef = useRef(isListening);
  useEffect(() => {
    const hasBegun = isListening && !wasListeningRef.current;
    wasListeningRef.current = isListening;
    if (hasBegun && isSampleOn) stopSample();
  }, [isListening, isSampleOn, stopSample]);
  useReadingWaits(isSampleOn, 'sample');
};
