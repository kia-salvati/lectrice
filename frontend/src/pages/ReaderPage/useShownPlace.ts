import { useMemo } from 'react';
import { readAloudSetting } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import type { Playback } from '../../hooks/usePlayback';
import type { OpenedDocument, ReadAloud } from '../../types/document';
import { buildPlaybackOrder, startingSentenceId } from '../../utils/playbackOrder';
import type { PlaybackOrder } from '../../utils/playbackOrder';

/** Where the book on the screen is: at the sentence that is read, or, while another book is heard, where it was left. */
export interface ShownPlace {
  sentenceId: number | null;
  blockIndex: number | null;
  /** What is read in this book, in order. */
  order: PlaybackOrder;
  readAloud: ReadAloud;
}

/** `playback`: null while another book is heard. */
export const useShownPlace = (document: OpenedDocument, playback: Playback | null): ShownPlace => {
  const [readAloud] = useStoredSetting(readAloudSetting);
  const heardOrder = playback?.order ?? null;
  const { blocks } = document;
  const order = useMemo(() => heardOrder ?? buildPlaybackOrder({ blocks }, readAloud), [heardOrder, blocks, readAloud]);
  if (playback !== null) return { sentenceId: playback.currentSentenceId, blockIndex: playback.currentBlockIndex, order, readAloud };
  const sentenceId = startingSentenceId(order, document.lastSentenceId);
  return { sentenceId, blockIndex: sentenceId === null ? null : order.blockIndexOfAny.get(sentenceId) ?? null, order, readAloud };
};
