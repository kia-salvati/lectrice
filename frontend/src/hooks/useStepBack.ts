import { useEffect, useRef } from 'react';
import type { ReadAloud, TocEntry } from '../types/document';
import type { PlaybackOrder } from '../utils/playbackOrder';
import { stepsBack } from '../utils/stepBack';
import type { PauseStyle } from '../utils/timeLeft';
import { stepBackSetting } from './settings';

interface UseStepBackArgs {
  order: PlaybackOrder;
  toc: readonly TocEntry[];
  currentSentenceId: number | null;
  heardAt: () => number | null;
  /** How the book sounds. Play right after a change of these is a trial of the new sound, not a return to the book. */
  sound: { voiceId: string | null; speedPercent: number; readAloud: ReadAloud; pauses: PauseStyle };
}

/** Answers how many sentences earlier Play should start now, after a long pause. */
export const useStepBack = ({ order, toc, currentSentenceId, heardAt, sound: { voiceId, speedPercent, readAloud, pauses } }: UseStepBackArgs): (() => number) => {
  const lastSoundRef = useRef({ voiceId, speedPercent, readAloud, pauses });
  const isTrialRef = useRef(false);
  useEffect(() => {
    const last = lastSoundRef.current;
    lastSoundRef.current = { voiceId, speedPercent, readAloud, pauses };
    // The voice that comes in once the list has loaded isn't a change.
    if (last.voiceId !== null && (last.voiceId !== voiceId || last.speedPercent !== speedPercent || last.readAloud !== readAloud || last.pauses !== pauses)) isTrialRef.current = true;
  }, [voiceId, speedPercent, readAloud, pauses]);

  return () => {
    const isTrial = isTrialRef.current;
    isTrialRef.current = false;
    const position = currentSentenceId === null ? undefined : order.positionOf.get(currentSentenceId);
    if (isTrial || position === undefined || stepBackSetting.get() === 'off') return 0;
    const heard = heardAt();
    const sentenceAt = (steps: number) => order.sentenceIds[position - steps];
    return stepsBack({
      pausedMs: heard === null ? null : Date.now() - heard,
      charsBefore: (steps) => (steps > position ? null : order.lengthFrom[position - steps].chars - order.lengthFrom[position - steps + 1].chars),
      // A part's title may not be read aloud itself, so it counts for the first sentence after it that is.
      isPartStart: (steps) => toc.some((entry) => entry.sentenceId <= sentenceAt(steps) && entry.sentenceId > (sentenceAt(steps + 1) ?? -1)),
    });
  };
};
