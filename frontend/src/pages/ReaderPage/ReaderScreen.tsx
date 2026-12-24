import { useCallback, useEffect, useMemo, useState } from 'react';
import { useAnnounce } from '../../components/Announcer/useAnnounce';
import { BackButton } from '../../components/BackButton/BackButton';
import { BookmarkMessage } from '../../components/BookmarkMessage/BookmarkMessage';
import { KeysPanel } from '../../components/KeysPanel/KeysPanel';
import { MiniPlayer } from '../../components/MiniPlayer/MiniPlayer';
import { ModalDialog } from '../../components/ModalDialog/ModalDialog';
import { PageViewer } from '../../components/PageViewer/PageViewer';
import { PillOffers } from '../../components/PillOffers/PillOffers';
import { ReadingView } from '../../components/ReadingView/ReadingView';
import { StatusBanner } from '../../components/StatusBanner/StatusBanner';
import { TOUCH_ONLY_QUERY } from '../../config/constants';
import { retryLeftNote, useLeftNotes } from '../../hooks/leftNotes';
import { useAudioExport } from '../../hooks/useAudioExport';
import { useBookmarks } from '../../hooks/useBookmarks';
import { useBookSearch } from '../../hooks/useBookSearch';
import { useChaptersPanel } from '../../hooks/useChaptersPanel';
import { useEscapeKey } from '../../hooks/useEscapeKey';
import { useFollowScroll } from '../../hooks/useFollowScroll';
import { useMediaQuery } from '../../hooks/useMediaQuery';
import { useNoteCard } from '../../hooks/useNoteCard';
import type { BookmarkMessage as Message } from '../../hooks/useNoteCard';
import { useOffer } from '../../hooks/useOffer';
import { usePlayback } from '../../hooks/usePlayback';
import { useReaderShortcuts } from '../../hooks/useReaderShortcuts';
import type { SpeechEngine } from '../../hooks/useSpeechEngine';
import type { Voices } from '../../hooks/useVoices';
import controls from '../../styles/controls.module.css';
import type { OpenedDocument } from '../../types/document';
import { audioErrorText } from '../../utils/audioErrorText';
import { bookmarkedTexts, marksByBlock } from '../../utils/bookmarkText';
import type { Move } from '../../utils/moves';
import { buildPageLabelLookup, formatPageMarker, planPageMarkers, printedLabel } from '../../utils/pages';
import { playerState } from '../../utils/playerStatus';
import { sentenceIdEnd } from '../../utils/sentences';
import { NO_OPEN_PANELS } from '../../utils/toastPlacement';
import type { OpenPanels } from '../../utils/toastPlacement';
import { sleepPart } from '../../utils/sleepText';
import { resolvePlayable } from '../../utils/playbackOrder';
import { fasterSpeed, slowerSpeed, speedAnnouncement, speedRate } from '../../utils/speed';
import { buildTocTree, chapterStep, tocLocation } from '../../utils/toc';
import { ReaderChapters } from './ReaderChapters';
import { ReaderNoteCard } from './ReaderNoteCard';
import styles from './ReaderPage.module.css';
import type { ReaderShell } from './readerShell';
import { ReaderPanel } from './ReaderPanel';
import { chapterLine, statusParts } from './readerText';
import { useBackOffer } from './useBackOffer';
import { useNotePause } from './useNotePause';
import { usePlayerPanel } from './usePlayerPanel';
import { usePressBeside } from './usePressBeside';

interface ReaderScreenProps {
  document: OpenedDocument;
  voices: Voices;
  engine: SpeechEngine;
  /** The place for "Chapters" in the strip; null until it is on the page. */
  stripSlot: HTMLElement | null;
  /** What is open beside the text, for the app's toasts; nothing again when the reader closes. */
  onOpenPanelsChange: (panels: OpenPanels) => void;
  shell?: ReaderShell;
}

const POPOVER_ID = 'player-popover';
const SHEET_ID = 'chapters-sheet';

/** How long a message about a bookmark stays. */
const MESSAGE_MS: Record<Message['kind'], number> = { bookmarked: 6000, noteSaved: 8000, deleted: 8000 };

const ENGINE_BANNER: Record<SpeechEngine['state'], string | null> = {
  checking: null,
  ready: null,
  failed: 'Speech engine failed to load. Playback is unavailable until it is restarted.',
  unreachable: "Can't reach the Lectrice server. Is it running?",
};

/** A loaded document: wires playback, export and follow-scroll to the components. */
export const ReaderScreen = ({ document, voices, engine, stripSlot, onOpenPanelsChange, shell }: ReaderScreenProps) => {
  const voiceId = voices.selectedVoiceId;
  const playback = usePlayback({ document, voiceId, canPlay: engine.state === 'ready', onEngineUnavailable: engine.markUnavailable });
  const exportState = useAudioExport(document.id, engine.markUnavailable);
  const bookmarks = useBookmarks(document.id, shell?.booksVersion);
  const notes = useNoteCard(document.id, bookmarks);
  const { card } = notes;
  const isCardInText = card?.place === 'text';
  const follow = useFollowScroll(playback.currentSentenceId, playback.currentBlockIndex, isCardInText);
  const search = useBookSearch(document.id, bookmarks.changes);
  const { setQuery } = search;
  const chapters = useChaptersPanel(document.toc.length > 0, () => setQuery(''));
  const panel = usePlayerPanel(shell);
  const leftNotes = useLeftNotes();
  const leftNote = leftNotes.find((note) => note.documentId === document.id);
  const leftElsewhere = leftNotes.find((note) => note.documentId !== document.id);
  const bookmarkTexts = useMemo(() => bookmarkedTexts(document, new Set(bookmarks.items.map((bookmark) => bookmark.sentenceId))), [document, bookmarks.items]);
  const marks = useMemo(() => marksByBlock(bookmarkTexts, new Set(bookmarks.items.filter((bookmark) => bookmark.note !== undefined).map((bookmark) => bookmark.sentenceId))), [bookmarkTexts, bookmarks.items]);
  const isBookmarked = playback.currentSentenceId !== null && bookmarkTexts.has(playback.currentSentenceId);
  const cardText = useMemo(() => (card === null ? undefined : bookmarkedTexts(document, new Set([card.sentenceId])).get(card.sentenceId)), [document, card]);
  const announce = useAnnounce();
  const hasNoKeys = useMediaQuery(TOUCH_ONLY_QUERY);
  const [showsKeys, setShowsKeys] = useState(false);
  /** The PDF page the viewer was opened with. */
  const [seenPage, setSeenPage] = useState<number | null>(null);
  const closeViewer = useCallback(() => setSeenPage(null), []);

  const onListeningChange = shell?.onListeningChange;
  const isListening = playback.status === 'playing' || playback.status === 'preparing';
  useEffect(() => {
    if (!onListeningChange) return;
    onListeningChange(isListening);
    return () => onListeningChange(false);
  }, [isListening, onListeningChange]);

  const { railShown } = chapters;
  const { isOpen: panelOpen } = panel;
  useEffect(() => {
    onOpenPanelsChange({ panelOpen, railOpen: railShown });
    return () => onOpenPanelsChange(NO_OPEN_PANELS);
  }, [panelOpen, railShown, onOpenPanelsChange]);

  const pageLabels = useMemo(() => buildPageLabelLookup(document.pages), [document.pages]);
  const markers = useMemo(() => planPageMarkers(document), [document]);
  const tree = useMemo(() => buildTocTree(document.toc), [document.toc]);
  const backPageText = playback.backPageIndex === null ? null : formatPageMarker(printedLabel(pageLabels, playback.backPageIndex));
  const backOffer = useBackOffer(playback.jumps, backPageText);
  const sentenceCount = useMemo(() => sentenceIdEnd(document), [document]);
  const location = useMemo(() => tocLocation(document.toc, playback.currentSentenceId), [document.toc, playback.currentSentenceId]);

  useNotePause(playback, card?.isWriting ?? false);
  useEscapeKey(notes.close, isCardInText);
  const pressBeside = usePressBeside(isCardInText, notes.close);
  const messageOffer = useOffer(notes.message !== null, notes.message?.id ?? 0, MESSAGE_MS[notes.message?.kind ?? 'bookmarked']);

  // Every move the reader asks for brings the view back to the current sentence.
  const move = (to: Move) => {
    notes.leave();
    playback.moveTo(to);
    follow.resumeFollowing();
  };
  const next = () => move({ kind: 'step', by: 1 });
  const previous = () => move({ kind: 'step', by: -1 });
  const selectSentence = (sentenceId: number) => move({ kind: 'jump', sentenceId });
  const selectFound = (sentenceId: number) => {
    selectSentence(sentenceId);
    // Playback goes on with the next sentence it reads; what was looked for is what the reader wants to see.
    if (!playback.order.positionOf.has(sentenceId)) follow.lookAt(sentenceId, playback.order.blockIndexOfAny.get(sentenceId) ?? null);
  };
  const goBack = () => {
    if (playback.jumps.backTo === null) return false;
    move({ kind: 'back' });
    return true;
  };
  const openFromPanel = (open: () => void) => () => {
    panel.setOpen(false);
    open();
  };
  const pressBookmark = () => {
    if (playback.currentSentenceId !== null) notes.press(playback.currentSentenceId);
  };
  const goToChapter = (direction: 1 | -1) => {
    const { currentSentenceId, order } = playback;
    if (currentSentenceId === null) return;
    const target = chapterStep(document.toc, currentSentenceId, direction, (start) => resolvePlayable(order, start) === currentSentenceId);
    if (target !== null) selectSentence(target);
  };
  const changeSpeed = (change: (percent: number) => number) => {
    const percent = change(playback.speedPercent);
    playback.setSpeedPercent(percent);
    announce(speedAnnouncement(percent));
  };
  useReaderShortcuts({
    togglePlay: playback.togglePlay,
    nextSentence: next,
    previousSentence: previous,
    nextParagraph: () => move({ kind: 'step', by: 1, unit: 'paragraph' }),
    previousParagraph: () => move({ kind: 'step', by: -1, unit: 'paragraph' }),
    nextChapter: () => goToChapter(1),
    previousChapter: () => goToChapter(-1),
    goBack,
    slower: () => changeSpeed(slowerSpeed),
    faster: () => changeSpeed(fasterSpeed),
    bookmark: pressBookmark,
    toggleChapters: chapters.toggleWithKey,
    find: chapters.openFind,
    // The desktop app answers this key on every screen itself.
    showKeys: () => {
      if (!shell) setShowsKeys(true);
    },
  });

  const currentLabel = playback.currentPageIndex === null ? '' : printedLabel(pageLabels, playback.currentPageIndex);
  const lastLabel = printedLabel(pageLabels, document.pageCount);
  const pageLabelOf = (pageIndex: number) => printedLabel(pageLabels, pageIndex);
  const state = playerState(engine.state, playback.status);
  const voiceStatus = shell?.voiceStatus ?? null;
  const engineMessage = voiceStatus === null ? ENGINE_BANNER[engine.state] : null;
  const pillStatus = statusParts({ state, voiceStatus, pageLabel: currentLabel, lastPageLabel: lastLabel, chapterTitle: location === null ? null : document.toc[location.chapterIndex].title, speedPercent: playback.speedPercent });

  // `location` is non-null only for a sentence inside the toc, so the sentence id is non-null with it.
  const chapterText = location === null || playback.currentSentenceId === null
    ? null
    : chapterLine({ toc: document.toc, location, sentenceId: playback.currentSentenceId, sentenceCount, order: playback.order, rate: speedRate(playback.speedPercent) });

  // Under the open chapters sheet it would be hidden; the sheet has its own line for it.
  const backButton = backPageText !== null && backOffer.isShown && <BackButton pageText={backPageText} onBack={goBack} onHeldChange={backOffer.setHeld} />;
  const bookmarkMessage = notes.message !== null && messageOffer.isShown && <BookmarkMessage key={notes.message.id} kind={notes.message.kind} onAddNote={openFromPanel(notes.addNote)} onUndo={notes.undo} onHeldChange={messageOffer.setHeld} />;
  const offers = (backButton || bookmarkMessage) && !chapters.isSheetOpen ? <PillOffers isFloating={!panel.isOpen}>{backButton}{bookmarkMessage}</PillOffers> : null;

  const noteCard = card !== null && cardText && (
    <ReaderNoteCard
      card={card}
      notes={notes}
      note={bookmarks.items.find((bookmark) => bookmark.sentenceId === card.sentenceId)?.note ?? null}
      text={cardText}
      pageText={formatPageMarker(pageLabelOf(cardText.pageIndex))}
      onFieldFocus={playback.waitForNote}
    />
  );

  const readerPanel = (
    <ReaderPanel
      id={POPOVER_ID}
      document={document}
      playback={playback}
      voices={voices}
      exportState={exportState}
      engineReady={engine.state === 'ready'}
      panel={panel}
      offers={offers}
      pageLabel={currentLabel}
      chapterText={chapterText}
      onMove={move}
      onOpenChapters={openFromPanel(chapters.openChapters)}
      onFind={openFromPanel(chapters.openFind)}
      isBookmarked={isBookmarked}
      onBookmark={isBookmarked ? openFromPanel(pressBookmark) : pressBookmark}
      onSeePage={setSeenPage}
      onShowKeys={shell || hasNoKeys ? undefined : () => setShowsKeys(true)}
      shell={shell}
    />
  );

  return (
    <>
      <div className={chapters.railShown ? styles.besideRail : undefined} {...pressBeside}>
        <div className={styles.banners}>
          {engineMessage && <StatusBanner message={engineMessage} actions={<button type="button" className={controls.button} onClick={engine.recheck}>Retry</button>} />}
          {bookmarks.problem && <StatusBanner message={bookmarks.problem} actions={<button type="button" className={controls.button} onClick={bookmarks.dismissProblem}>OK</button>} />}
          {leftNote && <StatusBanner message={leftNote.problem} actions={<button type="button" className={controls.button} onClick={() => notes.openLeftNote(leftNote)}>Open</button>} />}
          {leftElsewhere && <StatusBanner message={`In another book: ${leftElsewhere.problem}`} actions={<button type="button" className={controls.button} onClick={() => retryLeftNote(leftElsewhere)}>Save the note</button>} />}
          {playback.placeProblem && <StatusBanner message={playback.placeProblem} actions={<button type="button" className={controls.button} onClick={playback.dismissPlaceProblem}>OK</button>} />}
          {playback.audioError && (
            <StatusBanner
              message={audioErrorText(playback.audioError)}
              actions={(
                <>
                  <button type="button" className={controls.button} onClick={playback.retryAudio}>Try again</button>
                  {playback.audioError.name !== 'SoundOutputFailed' && <button type="button" className={controls.button} onClick={playback.skipFailedSentence}>Skip sentence</button>}
                </>
              )}
            />
          )}
        </div>
        <ReadingView
          document={document}
          activeSentenceId={playback.currentSentenceId}
          activeBlockIndex={playback.currentBlockIndex}
          isPreparing={playback.status === 'preparing'}
          readAloud={playback.readAloud}
          bookmarkMarks={marks}
          foundQuery={chapters.railShown || chapters.isSheetOpen ? search.answeredQuery : ''}
          markers={markers}
          pageLabels={pageLabels}
          onSentenceSelect={selectSentence}
          onPageSelect={setSeenPage}
          onSignPress={notes.press}
          onBlockSelect={(blockIndex) => move({ kind: 'jump', blockIndex })}
        >
          {isCardInText && noteCard}
        </ReadingView>
        {!isCardInText && noteCard}
      </div>
      <MiniPlayer
        playerState={state}
        statusParts={pillStatus}
        sleep={sleepPart(playback.sleep.choice, playback.sleep.minutesLeft)}
        canGoBack={playback.position > 0}
        canGoForward={playback.position < playback.playableCount - 1}
        showBackToCurrent={!follow.isFollowing}
        onTogglePlay={playback.togglePlay}
        onPrevious={previous}
        onNext={next}
        onBackToCurrent={follow.resumeFollowing}
        offers={offers}
        popover={readerPanel}
        popoverId={POPOVER_ID}
        isPopoverOpen={panel.isOpen}
        onPopoverOpenChange={panel.setOpen}
        showChaptersButton={!chapters.railShown}
        isChaptersOpen={chapters.isSheetOpen}
        chaptersPanelId={SHEET_ID}
        onToggleChapters={chapters.toggleSheet}
      />
      {showsKeys && <ModalDialog title="Keys" size="wide" onClose={() => setShowsKeys(false)}><KeysPanel isDesktop={false} /></ModalDialog>}
      {seenPage !== null && <PageViewer documentId={document.id} firstPage={seenPage} pageCount={document.pageCount} pageLabelOf={pageLabelOf} onClose={closeViewer} />}
      <ReaderChapters
        sheetId={SHEET_ID}
        stripSlot={stripSlot}
        chapters={chapters}
        bookTitle={document.title}
        toc={document.toc}
        tree={tree}
        sentenceCount={sentenceCount}
        currentSentenceId={playback.currentSentenceId}
        location={location}
        pageLabelOf={pageLabelOf}
        search={search}
        bookmarks={bookmarks}
        bookmarkTexts={bookmarkTexts}
        onOpenNote={notes.openInDialog}
        backPageText={backPageText}
        onBack={goBack}
        onSelect={selectSentence}
        onSelectFound={selectFound}
      />
    </>
  );
};
