import { ChapterLine } from '../../components/ChapterLine/ChapterLine';
import { ExportSection } from '../../components/ExportSection/ExportSection';
import { PlacePart } from '../../components/PlayerPopover/PlacePart';
import { PlayerPopover } from '../../components/PlayerPopover/PlayerPopover';
import { SoundPart } from '../../components/PlayerPopover/SoundPart';
import { TimeLeft } from '../../components/PlayerPopover/TimeLeft';
import { ReadAloudSwitches } from '../../components/ReadAloudSwitches/ReadAloudSwitches';
import type { AudioExportState } from '../../hooks/useAudioExport';
import { usePauses } from '../../hooks/settings';
import type { Playback } from '../../hooks/usePlayback';
import type { Speech } from '../../player/useSpeech';
import controls from '../../styles/controls.module.css';
import type { OpenedDocument } from '../../types/document';
import type { Move } from '../../utils/moves';
import { secondsToHear } from '../../utils/timeLeft';
import { exportContext } from './exportContext';
import { ReaderExport } from './ReaderExport';
import { ReaderVoices } from './ReaderVoices';
import styles from './ReaderPage.module.css';
import type { ReaderShell } from './readerShell';
import { locationText, positionText } from './readerText';
import type { ChapterLineText } from './readerText';
import type { PlayerPanel } from './usePlayerPanel';

interface ReaderPanelProps {
  id: string;
  document: OpenedDocument;
  playback: Playback;
  speech: Speech;
  exportState: AudioExportState;
  panel: PlayerPanel;
  /** The way back after a jump and what was just done with a bookmark; null while there is neither. */
  offers: React.ReactNode;
  /** The printed label of the current page. */
  pageLabel: string;
  /** Null before the first chapter or in a book without any. */
  chapterText: ChapterLineText | null;
  onMove: (move: Move) => void;
  onOpenChapters: () => void;
  onFind: () => void;
  /** The current sentence has a bookmark. */
  isBookmarked: boolean;
  onBookmark: () => void;
  onSeePage: (pageIndex: number) => void;
  /** Without it the keys are listed somewhere else (the desktop's settings), or nobody has any. */
  onShowKeys?: () => void;
  /** The desktop has them in its settings. */
  onShowPausesAndWords?: () => void;
  shell?: ReaderShell;
}

/** Fills the ⋯ panel's groups from the reader's state. */
export const ReaderPanel = ({ id, document, playback, speech, exportState, panel, offers, pageLabel, chapterText, onMove, onOpenChapters, onFind, isBookmarked, onBookmark, onSeePage, onShowKeys, onShowPausesAndWords, shell }: ReaderPanelProps) => {
  const { voices } = speech;
  const pauses = usePauses();
  const { exportChoice, chooseExport, exportRef, voiceList, openVoices, leaveVoices } = panel;
  const voice = voices.voices.find(({ id: voiceId }) => voiceId === voices.selectedVoiceId) ?? null;
  const hasExport = exportState.job !== null || exportState.isStarting || exportState.error !== null;

  if (voiceList === 'open' && !shell?.noVoiceNotice) return <ReaderVoices id={id} voices={voices} offers={offers} onBack={leaveVoices} />;
  return (
    <PlayerPopover
      id={id}
      place={(
        <PlacePart
          offers={offers}
          position={playback.position}
          playableCount={playback.playableCount}
          positionText={positionText(playback.position, playback.playableCount, pageLabel)}
          timeLeft={<TimeLeft seconds={playback.secondsLeft} isFinished={playback.status === 'ended'} />}
          onSeek={(position) => onMove({ kind: 'jump', position })}
          chapterSection={chapterText && <ChapterLine {...chapterText} onOpen={onOpenChapters} />}
          locationText={locationText(pageLabel, playback.currentPageIndex, document.pageCount)}
          onOpenChapters={onOpenChapters}
          onFind={onFind}
          isBookmarked={isBookmarked}
          onBookmark={onBookmark}
          onSeePage={() => {
            if (playback.currentPageIndex !== null) onSeePage(playback.currentPageIndex);
          }}
        />
      )}
      sound={(
        <SoundPart
          speedPercent={playback.speedPercent}
          onSpeedChange={playback.setSpeedPercent}
          voice={voices.status === 'ready' ? voice : null}
          voicesFailed={voices.status === 'failed'}
          onRetryVoices={voices.retry}
          onOpenVoices={openVoices}
          isBackFromVoices={voiceList === 'left'}
          noVoiceNotice={shell?.noVoiceNotice}
          voiceModelName={shell?.voiceModelName ?? null}
          sleep={playback.sleep}
          isPlaying={playback.status === 'playing' || playback.status === 'preparing'}
        />
      )}
      book={(
        <>
          <ReadAloudSwitches value={playback.readAloud} onChange={playback.setReadAloud} />
          <ExportSection isOpen={exportChoice ?? hasExport} onOpenChange={chooseExport} ref={exportRef}>
            <ReaderExport
              documentTitle={document.title}
              context={exportContext({ exportState, speech, readAloud: playback.readAloud, pauses, bookSeconds: secondsToHear(playback.order.lengthFrom[0], { pauses, rate: 1 }) })}
              shell={shell}
            />
          </ExportSection>
        </>
      )}
      footer={shell ? shell.panelNotice : (
        <div className={styles.more}>
          {onShowPausesAndWords && <button type="button" className={controls.button} onClick={onShowPausesAndWords}>Pauses and words…</button>}
          {onShowKeys && <button type="button" className={controls.button} onClick={onShowKeys}>Keys…</button>}
        </div>
      )}
    />
  );
};
