import { useMemo } from 'react';
import { ChapterLine } from '../../components/ChapterLine/ChapterLine';
import { ExportSection } from '../../components/ExportSection/ExportSection';
import { PlacePart } from '../../components/PlayerPopover/PlacePart';
import { PlayerPopover } from '../../components/PlayerPopover/PlayerPopover';
import { SoundPart } from '../../components/PlayerPopover/SoundPart';
import { ReadAloudSwitches } from '../../components/ReadAloudSwitches/ReadAloudSwitches';
import { SECONDS_PER_CHAR } from '../../config/constants';
import type { AudioExportState } from '../../hooks/useAudioExport';
import type { Playback } from '../../hooks/usePlayback';
import type { Voices } from '../../hooks/useVoices';
import controls from '../../styles/controls.module.css';
import type { OpenedDocument } from '../../types/document';
import type { Move } from '../../utils/moves';
import { formatTimeLeft } from '../../utils/time';
import { groupVoices } from '../../utils/voices';
import { ReaderExport } from './ReaderExport';
import styles from './ReaderPage.module.css';
import type { ReaderShell } from './readerShell';
import { locationText, positionText } from './readerText';
import type { ChapterLineText } from './readerText';
import type { PlayerPanel } from './usePlayerPanel';

interface ReaderPanelProps {
  id: string;
  document: OpenedDocument;
  playback: Playback;
  voices: Voices;
  exportState: AudioExportState;
  engineReady: boolean;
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
  shell?: ReaderShell;
}

/** Fills the ⋯ panel's groups from the reader's state. */
export const ReaderPanel = ({ id, document, playback, voices, exportState, engineReady, panel, offers, pageLabel, chapterText, onMove, onOpenChapters, onFind, isBookmarked, onBookmark, onSeePage, onShowKeys, shell }: ReaderPanelProps) => {
  const { exportChoice, chooseExport, exportRef } = panel;
  const voiceId = voices.selectedVoiceId;
  const voiceGroups = useMemo(() => groupVoices(voices.voices), [voices.voices]);
  const voiceNameOf = (voice: string | null): string => (voice === null ? '' : voices.voices.find((candidate) => candidate.id === voice)?.name ?? voice);
  const hasExport = exportState.job !== null || exportState.isStarting || exportState.error !== null;

  return (
    <PlayerPopover
      id={id}
      place={(
        <PlacePart
          offers={offers}
          position={playback.position}
          playableCount={playback.playableCount}
          positionText={positionText(playback.position, playback.playableCount, pageLabel)}
          timeLeftText={formatTimeLeft(playback.secondsLeft)}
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
          voiceGroups={voiceGroups}
          voiceId={voiceId ?? ''}
          voicesAvailable={voices.status === 'ready'}
          voicesFailed={voices.status === 'failed'}
          onRetryVoices={voices.retry}
          onVoiceChange={voices.selectVoice}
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
              exportState={exportState}
              voiceName={voiceNameOf(voiceId)}
              fileVoiceName={voiceNameOf(exportState.job?.voiceId ?? voiceId)}
              readAloud={playback.readAloud}
              canStart={engineReady && voiceId !== null}
              onStart={() => {
                if (voiceId !== null) exportState.start(voiceId, playback.readAloud);
              }}
              bookSeconds={playback.order.charsFrom[0] * SECONDS_PER_CHAR}
              shell={shell}
            />
          </ExportSection>
        </>
      )}
      footer={onShowKeys ? <button type="button" className={`${controls.button} ${styles.keys}`} onClick={onShowKeys}>Keys…</button> : shell?.panelNotice}
    />
  );
};
