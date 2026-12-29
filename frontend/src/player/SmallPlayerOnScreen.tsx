import { PillOffers } from '../components/PillOffers/PillOffers';
import { SmallPlayer } from '../components/SmallPlayer/SmallPlayer';
import type { DocumentId } from '../types/document';
import { sleepPart } from '../utils/sleepText';
import { PlayerNews } from './PlayerNews';
import { returnToSentence, startAgain, step, togglePlay, useHasNews, usePlayer } from './playerStore';
import { useSmallPlayer } from './useSmallPlayer';

interface SmallPlayerOnScreenProps {
  isLibrary: boolean;
  isInSettings?: boolean;
  onOpenBook: (documentId: DocumentId) => void;
  onLibrary: () => void;
}

/** The heard book on every screen but its own, once it was played, and in the open settings. */
export const SmallPlayerOnScreen = ({ isLibrary, isInSettings = false, onOpenBook, onLibrary }: SmallPlayerOnScreenProps) => {
  const shown = useSmallPlayer({ isLibrary, isInSettings });
  const documentId = usePlayer((player) => player.heard?.document.id ?? null);
  const canGoBack = usePlayer(({ playback }) => playback !== null && playback.position > 0);
  const canGoForward = usePlayer(({ playback }) => playback !== null && playback.position < playback.playableCount - 1);
  const sleepChoice = usePlayer((player) => player.playback?.sleep.choice ?? 'off');
  const sleepMinutesLeft = usePlayer((player) => player.playback?.sleep.minutesLeft ?? null);
  // A book on the screen tells the news itself, above whatever it has there.
  const isBookShown = usePlayer((player) => player.shown !== null);
  const hasNews = useHasNews() && !isBookShown && !isInSettings;
  if (documentId === null || shown === null) return null;

  return (
    <SmallPlayer
      shown={shown}
      sleep={sleepPart(sleepChoice, sleepMinutesLeft)}
      canGoBack={canGoBack}
      canGoForward={canGoForward}
      isInDialog={isInSettings}
      onTogglePlay={togglePlay}
      onPrevious={() => step(-1)}
      onNext={() => step(1)}
      onStartAgain={startAgain}
      onLibrary={onLibrary}
      onOpenBook={() => {
        returnToSentence();
        onOpenBook(documentId);
      }}
      offers={hasNews && <PillOffers isFloating><PlayerNews /></PillOffers>}
    />
  );
};
