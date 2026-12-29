import { useMemo } from 'react';
import { documentTitle } from '../utils/documentTitle';
import { hasSmallPlayer, smallPlayer } from '../utils/smallPlayer';
import type { SmallPlayer, SmallPlayerScreen } from '../utils/smallPlayer';
import { heardPageLabel, usePlayer } from './playerStore';

interface UseSmallPlayerArgs extends SmallPlayerScreen {
  /** The open settings cover the pill of the book's own page, so there it is needed, too. */
  isInSettings?: boolean;
}

/** What the small player of this screen shows; null: there is none. */
export const useSmallPlayer = ({ isLibrary, isInSettings = false }: UseSmallPlayerArgs): SmallPlayer | null => {
  const document = usePlayer((player) => player.heard?.document ?? null);
  const status = usePlayer((player) => player.playback?.status ?? null);
  const wasPlayed = usePlayer((player) => player.wasPlayed);
  const isOnItsPage = usePlayer((player) => player.shown !== null && player.shown.id === player.heard?.document.id);
  const isWaiting = usePlayer((player) => player.playback?.isWaiting() ?? false);
  const hasFailed = usePlayer((player) => (player.playback?.failure ?? null) !== null);
  const pageLabel = usePlayer(heardPageLabel);
  return useMemo(() => {
    if (document === null || status === null || !hasSmallPlayer({ wasPlayed, isOnItsPage: isOnItsPage && !isInSettings })) return null;
    return smallPlayer({ title: documentTitle(document), pageLabel, status, isWaiting, hasFailed }, { isLibrary });
  }, [document, status, wasPlayed, isOnItsPage, isInSettings, isWaiting, hasFailed, pageLabel, isLibrary]);
};
