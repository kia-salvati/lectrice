import { MiniPlayer } from '../../components/MiniPlayer/MiniPlayer';
import { usePauses } from '../../hooks/settings';
import { useAudioExport } from '../../hooks/useAudioExport';
import type { ChaptersPanel } from '../../hooks/useChaptersPanel';
import type { KeptFocus } from '../../hooks/useKeptFocus';
import type { Playback } from '../../hooks/usePlayback';
import { startAgain } from '../../player/playerStore';
import type { Speech } from '../../player/useSpeech';
import type { OpenedDocument } from '../../types/document';
import { documentTitle } from '../../utils/documentTitle';
import type { Move } from '../../utils/moves';
import { printedLabel } from '../../utils/pages';
import { playerState } from '../../utils/playerStatus';
import { shortTitle } from '../../utils/shortTitle';
import { sleepPart } from '../../utils/sleepText';
import { speedRate } from '../../utils/speed';
import type { TocLocation } from '../../utils/toc';
import { ReaderPanel } from './ReaderPanel';
import type { ReaderShell } from './readerShell';
import { chapterLine, statusParts } from './readerText';
import type { PlayerPanel } from './usePlayerPanel';

interface ReaderPlayerProps {
  document: OpenedDocument;
  playback: Playback;
  speech: Speech;
  panel: PlayerPanel;
  chapters: ChaptersPanel;
  /** The chapters sheet, for its button. */
  sheetId: string;
  /** Null before the first chapter or in a book without any. */
  location: TocLocation | null;
  sentenceCount: number;
  pageLabels: ReadonlyMap<number, string>;
  /** The way back after a jump and what was just done with a bookmark; null while there is neither. */
  offers: React.ReactNode;
  showBackToCurrent: boolean;
  onBackToCurrent: () => void;
  onMove: (move: Move) => void;
  onLibrary: () => void;
  focus: KeptFocus;
  onOpenChapters: () => void;
  onFind: () => void;
  isBookmarked: boolean;
  onBookmark: () => void;
  onSeePage: (pageIndex: number) => void;
  onShowKeys?: () => void;
  onShowPausesAndWords?: () => void;
  shell?: ReaderShell;
}

const POPOVER_ID = 'player-popover';

/** The pill and its ⋯ panel, under the book that is heard. */
export const ReaderPlayer = ({ document, playback, speech, panel, chapters, sheetId, location, sentenceCount, pageLabels, offers, showBackToCurrent, onBackToCurrent, onMove, onLibrary, focus, onOpenChapters, onFind, isBookmarked, onBookmark, onSeePage, onShowKeys, onShowPausesAndWords, shell }: ReaderPlayerProps) => {
  const { engine } = speech;
  const exportState = useAudioExport(document.id, engine.version, engine.checkAgain);
  const pauses = usePauses();
  const { currentSentenceId, currentPageIndex, order, position, speedPercent } = playback;
  const pageLabel = currentPageIndex === null ? '' : printedLabel(pageLabels, currentPageIndex);
  const state = playerState(engine.isComing && playback.status === 'preparing' ? 'checking' : engine.state, playback.status);
  const pillStatus = statusParts({
    state,
    voiceStatus: shell?.voiceStatus ?? null,
    pageLabel,
    lastPageLabel: printedLabel(pageLabels, document.pageCount),
    chapterTitle: location === null ? null : document.toc[location.chapterIndex].title,
    speedPercent,
    bookTitle: shortTitle(documentTitle(document)),
  });
  // `location` is non-null only for a sentence inside the toc, so the sentence id is non-null with it.
  const chapterText = location === null || currentSentenceId === null
    ? null
    : chapterLine({ toc: document.toc, location, sentenceId: currentSentenceId, sentenceCount, order, pace: { pauses, rate: speedRate(speedPercent) }, isFinished: playback.status === 'ended' });

  return (
    <MiniPlayer
      playerState={state}
      canBringVoice={engine.bring !== null}
      statusParts={pillStatus}
      sleep={sleepPart(playback.sleep.choice, playback.sleep.minutesLeft)}
      canGoBack={position > 0}
      canGoForward={position < playback.playableCount - 1}
      showBackToCurrent={showBackToCurrent}
      onTogglePlay={playback.togglePlay}
      onStartAgain={startAgain}
      onLibrary={onLibrary}
      focus={focus}
      onPrevious={() => onMove({ kind: 'step', by: -1 })}
      onNext={() => onMove({ kind: 'step', by: 1 })}
      onBackToCurrent={onBackToCurrent}
      offers={offers}
      popover={(
        <ReaderPanel
          id={POPOVER_ID}
          document={document}
          playback={playback}
          speech={speech}
          exportState={exportState}
          panel={panel}
          offers={offers}
          pageLabel={pageLabel}
          chapterText={chapterText}
          onMove={onMove}
          onOpenChapters={onOpenChapters}
          onFind={onFind}
          isBookmarked={isBookmarked}
          onBookmark={onBookmark}
          onSeePage={onSeePage}
          onShowKeys={onShowKeys}
          onShowPausesAndWords={onShowPausesAndWords}
          shell={shell}
        />
      )}
      popoverId={POPOVER_ID}
      isPopoverOpen={panel.isOpen}
      onPopoverOpenChange={panel.setOpen}
      showChaptersButton={!chapters.railShown}
      isChaptersOpen={chapters.isSheetOpen}
      chaptersPanelId={sheetId}
      onToggleChapters={chapters.toggleSheet}
    />
  );
};
