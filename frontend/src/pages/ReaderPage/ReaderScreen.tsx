import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useAnnounce } from '../../components/Announcer/useAnnounce';
import { BackButton } from '../../components/BackButton/BackButton';
import { BookmarkMessage } from '../../components/BookmarkMessage/BookmarkMessage';
import { KeysPanel } from '../../components/KeysPanel/KeysPanel';
import { LectriceWords } from '../../components/LectriceWords/LectriceWords';
import { ListenButton } from '../../components/ListenButton/ListenButton';
import { ModalDialog } from '../../components/ModalDialog/ModalDialog';
import { PageViewer } from '../../components/PageViewer/PageViewer';
import { PausesRow } from '../../components/PausesRow/PausesRow';
import { PillOffers } from '../../components/PillOffers/PillOffers';
import { ReadingView } from '../../components/ReadingView/ReadingView';
import { StatusBanner } from '../../components/StatusBanner/StatusBanner';
import { TOUCH_ONLY_QUERY } from '../../config/constants';
import { retryLeftNote, useLeftNotes } from '../../hooks/leftNotes';
import { speedSetting } from '../../hooks/settings';
import { useBookmarks } from '../../hooks/useBookmarks';
import { useChaptersPanel } from '../../hooks/useChaptersPanel';
import { useEscapeKey } from '../../hooks/useEscapeKey';
import { useFollowScroll } from '../../hooks/useFollowScroll';
import { useKeptFocus } from '../../hooks/useKeptFocus';
import { useMediaQuery } from '../../hooks/useMediaQuery';
import { useNoteCard } from '../../hooks/useNoteCard';
import type { BookmarkMessage as Message } from '../../hooks/useNoteCard';
import { useIsPillCovered } from '../../hooks/openDialogs';
import { useOffer } from '../../hooks/useOffer';
import { useShortcuts } from '../../hooks/useShortcuts';
import type { SpeechEngine } from '../../hooks/useSpeechEngine';
import { voiceThatReads } from '../../player/cannotSpeak';
import { goBackToWaiting, holdReading, listenTo, tellMessage, useHasNews, usePlaybackOf, usePlayer } from '../../player/playerStore';
import { PlayerNews } from '../../player/PlayerNews';
import { useReadingWaits } from '../../player/useReadingWaits';
import type { Speech } from '../../player/useSpeech';
import controls from '../../styles/controls.module.css';
import type { OpenedDocument } from '../../types/document';
import { documentTitle } from '../../utils/documentTitle';
import { bookmarkedTexts, marksByBlock } from '../../utils/bookmarkText';
import type { Move } from '../../utils/moves';
import { buildPageLabelLookup, formatPageMarker, planPageMarkers, printedLabel } from '../../utils/pages';
import { sentenceIdEnd } from '../../utils/sentences';
import { NO_OPEN_PANELS } from '../../utils/toastPlacement';
import type { OpenPanels } from '../../utils/toastPlacement';
import { NO_JUMPS } from '../../utils/jumpHistory';
import { firstPlayableFromBlock, listeningStart, resolvePlayable } from '../../utils/playbackOrder';
import { fasterSpeed, slowerSpeed, speedAnnouncement } from '../../utils/speed';
import { buildTocTree, chapterStep, tocLocation } from '../../utils/toc';
import { voiceFailureText } from '../../utils/voiceFailureText';
import { ReaderChapters } from './ReaderChapters';
import { ReaderLook } from './ReaderLook';
import { ReaderNoteCard } from './ReaderNoteCard';
import styles from './ReaderPage.module.css';
import { ReaderPlayer } from './ReaderPlayer';
import type { ReaderShell } from './readerShell';
import { useBackOffer } from './useBackOffer';
import { useFind } from './useFind';
import { useLookPanel } from './useLookPanel';
import { usePlayerPanel } from './usePlayerPanel';
import { usePressBeside } from './usePressBeside';
import { useShownPlace } from './useShownPlace';
import { useTextPress } from './useTextPress';

interface ReaderScreenProps {
  document: OpenedDocument;
  speech: Speech;
  /** The places for "Chapters" and for "Aa" in the strip; null until they are on the page. */
  chaptersSlot: HTMLElement | null;
  lookSlot: HTMLElement | null;
  onLibrary: () => void;
  /** What is open beside the text, for the app's toasts; nothing again when the reader closes. */
  onOpenPanelsChange: (panels: OpenPanels) => void;
  shell?: ReaderShell;
}

const SHEET_ID = 'chapters-sheet';

/** What was pressed in the text. */
type PressedText = { sentenceId: number } | { blockIndex: number };
/** What the reader had before the press. `sentenceId`: null while another book was heard. */
interface PlaceBefore { sentenceId: number | null; isFollowing: boolean; }

/** How long a message about a bookmark stays. */
const MESSAGE_MS: Record<Message['kind'], number> = { bookmarked: 6000, noteSaved: 8000, deleted: 8000 };

const ENGINE_BANNER: Record<SpeechEngine['state'], string | null> = {
  checking: null,
  ready: null,
  failed: 'Speech engine failed to load. Playback is unavailable until it is restarted.',
  unreachable: "Can't reach the Lectrice server. Is it running?",
};

/** A loaded document: wires its text, bookmarks and chapters, and the player if it is the book that is heard. */
export const ReaderScreen = ({ document, speech, chaptersSlot, lookSlot, onLibrary, onOpenPanelsChange, shell }: ReaderScreenProps) => {
  const { engine } = speech;
  /** Null while another book is heard. Then the keys and buttons for the voice are that book's, and moving here only moves the view. */
  const playback = usePlaybackOf(document.id);
  const readSentenceId = playback?.currentSentenceId ?? null;
  const place = useShownPlace(document, playback);
  const { order } = place;
  const { blocks } = document;
  const bookmarks = useBookmarks(document.id, blocks, shell?.booksVersion);
  const notes = useNoteCard(document.id, blocks, bookmarks);
  const { card } = notes;
  /** Undefined for a note that was left at a sentence the text doesn't have any more. */
  const cardText = useMemo(() => (card === null ? undefined : bookmarkedTexts({ blocks }, new Set([card.sentenceId])).get(card.sentenceId)), [blocks, card]);
  const isCardInText = card?.place === 'text' && cardText !== undefined;
  /** The PDF page the viewer was opened with. */
  const [seenPage, setSeenPage] = useState<number | null>(null);
  const closeViewer = useCallback(() => setSeenPage(null), []);
  const pageLabels = useMemo(() => buildPageLabelLookup(document.pages), [document.pages]);
  const pageLabelOf = useCallback((pageIndex: number) => printedLabel(pageLabels, pageIndex), [pageLabels]);

  const textPress = useTextPress<PressedText, PlaceBefore>({
    placeId: place.sentenceId,
    go: (pressed) => {
      const before = { sentenceId: readSentenceId, isFollowing: follow.isFollowing };
      listenAt(pressed);
      return before;
    },
    takeBack: ({ sentenceId, isFollowing }) => {
      if (sentenceId === null) goBackToWaiting();
      else playback?.moveTo({ kind: 'jump', sentenceId });
      if (!isFollowing) follow.stopFollowing();
    },
  });
  /** Not while a second press may come: the view would move under it. */
  const goingTo = textPress.isSettled ? textPress.marked : null;
  const follow = useFollowScroll(goingTo?.sentenceId ?? place.sentenceId, goingTo?.blockIndex ?? place.blockIndex, isCardInText);
  const { search, steps } = useFind({ document, order, notesVersion: bookmarks.changes, follow, pageLabelOf });
  const chapters = useChaptersPanel(document.toc.length > 0, { onShowChapters: search.putAway, onFind: search.bringBack });
  // Not `playback`: that is gone for a moment, too, when the text of this book was made again.
  const isHeard = usePlayer((player) => player.heard?.document.id === document.id);
  const panel = usePlayerPanel(playback === null ? undefined : shell, isHeard);
  const leftNotes = useLeftNotes();
  const leftNote = leftNotes.find((note) => note.documentId === document.id);
  const leftElsewhere = leftNotes.find((note) => note.documentId !== document.id);
  const bookmarkTexts = useMemo(() => bookmarkedTexts({ blocks }, new Set(bookmarks.items.map((bookmark) => bookmark.sentenceId))), [blocks, bookmarks.items]);
  const marks = useMemo(() => marksByBlock(bookmarkTexts, new Set(bookmarks.items.filter((bookmark) => bookmark.note !== undefined).map((bookmark) => bookmark.sentenceId))), [bookmarkTexts, bookmarks.items]);
  const isBookmarked = readSentenceId !== null && bookmarkTexts.has(readSentenceId);
  const announce = useAnnounce();
  const hasNoKeys = useMediaQuery(TOUCH_ONLY_QUERY);
  const look = useLookPanel(panel.isOpen || chapters.isSheetOpen);
  const [showsKeys, setShowsKeys] = useState(false);
  const [showsPausesAndWords, setShowsPausesAndWords] = useState(false);

  const { railShown } = chapters;
  const panelOpen = panel.isOpen && playback !== null;
  useEffect(() => {
    onOpenPanelsChange({ panelOpen, railOpen: railShown });
    return () => onOpenPanelsChange(NO_OPEN_PANELS);
  }, [panelOpen, railShown, onOpenPanelsChange]);

  const markers = useMemo(() => planPageMarkers({ blocks }), [blocks]);
  const tree = useMemo(() => buildTocTree(document.toc), [document.toc]);
  const backPageIndex = playback?.backPageIndex ?? null;
  const backPageText = backPageIndex === null ? null : formatPageMarker(printedLabel(pageLabels, backPageIndex));
  const backOffer = useBackOffer(playback?.jumps ?? NO_JUMPS, backPageText);
  const sentenceCount = useMemo(() => sentenceIdEnd({ blocks }), [blocks]);
  const location = useMemo(() => tocLocation(document.toc, place.sentenceId), [document.toc, place.sentenceId]);

  useReadingWaits(card?.isWriting ?? false);
  useEscapeKey(notes.close, isCardInText);
  const pressBeside = usePressBeside(isCardInText || look.isOpen, isCardInText ? notes.close : look.close);
  const hasNews = useHasNews();
  /** Of the pill, or of what stands in its place in a book that is only shown. */
  const focus = useKeptFocus(playback === null ? 'listen' : playback.status === 'ended' ? 'finished' : 'pill');
  const messageOffer = useOffer(notes.message !== null, notes.message?.id ?? 0, MESSAGE_MS[notes.message?.kind ?? 'bookmarked'], useIsPillCovered());

  // The name of this book was pressed in the player of the settings: the reader wants to see the sentence that is read.
  const returns = usePlayer((player) => player.returns);
  const seenReturnsRef = useRef(returns);
  useEffect(() => {
    if (returns === seenReturnsRef.current) return;
    seenReturnsRef.current = returns;
    if (playback === null) return;
    panel.setOpen(false);
    if (chapters.isSheetOpen) chapters.closeSheet();
    notes.leave();
    follow.resumeFollowing();
  });

  const lookAt = (sentenceId: number) => follow.lookAt(sentenceId, order.blockIndexOfAny.get(sentenceId) ?? null);
  // Every move the reader asks for brings the view back to the current sentence.
  const move = (to: Move) => {
    if (playback === null) return;
    notes.leave();
    playback.moveTo(to);
    follow.resumeFollowing();
  };
  /** A chapter or a bookmark: where the book is heard the voice goes there, elsewhere only the view. */
  const goTo = (sentenceId: number) => {
    if (playback !== null) move({ kind: 'jump', sentenceId });
    else lookAt(sentenceId);
  };
  const listenHere = (sentenceId: number | null) => {
    notes.leave();
    listenTo(document, sentenceId);
    follow.resumeFollowing();
  };
  /** Moves the voice to what was pressed. */
  const listenAt = (pressed: PressedText) => {
    if (playback !== null) move({ kind: 'jump', ...pressed });
    else listenHere('sentenceId' in pressed ? pressed.sentenceId : firstPlayableFromBlock(order, pressed.blockIndex));
  };
  /** It may be the first of two. Marked is what the voice will read: the next sentence after one that isn't read aloud. Behind the last one that is read a press does nothing. */
  const press = (pressed: PressedText) => {
    const sentenceId = 'sentenceId' in pressed ? resolvePlayable(order, pressed.sentenceId) : firstPlayableFromBlock(order, pressed.blockIndex);
    const blockIndex = sentenceId === null ? undefined : order.blockIndexOfAny.get(sentenceId);
    if (sentenceId !== null && blockIndex !== undefined) textPress.press(pressed, { sentenceId, blockIndex });
  };
  const selectBookmark = (sentenceId: number) => {
    goTo(sentenceId);
    // Playback goes on with the next sentence it reads; the bookmark is what the reader wants to see.
    if (!order.positionOf.has(sentenceId)) lookAt(sentenceId);
  };
  const goBack = () => {
    if ((playback?.jumps ?? NO_JUMPS).backTo === null) return false;
    move({ kind: 'back' });
    return true;
  };
  const openFromPanel = (open: () => void) => () => {
    panel.setOpen(false);
    open();
  };
  const openLook = () => {
    panel.setOpen(false);
    if (chapters.isSheetOpen) chapters.closeSheet();
    look.open();
  };
  const pressBookmark = () => {
    if (playback === null) tellMessage('nothingIsRead');
    else if (readSentenceId !== null) notes.press(readSentenceId);
  };
  const goToChapter = (direction: 1 | -1) => {
    if (readSentenceId === null) return;
    const target = chapterStep(document.toc, readSentenceId, direction, (start) => resolvePlayable(order, start) === readSentenceId);
    if (target !== null) goTo(target);
  };
  const changeSpeed = (change: (percent: number) => number) => {
    if (playback === null) return;
    const percent = change(speedSetting.get());
    speedSetting.set(percent);
    announce(speedAnnouncement(percent));
  };
  // Space is the heard book's on every screen: `HeardBook` has it.
  useShortcuts({
    nextSentence: () => move({ kind: 'step', by: 1 }),
    previousSentence: () => move({ kind: 'step', by: -1 }),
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

  /** The banner of the engine or the shell's own line says it. */
  const isVoiceAway = playback?.failure?.reason === 'noVoice' && engine.state !== 'ready';
  const engineMessage = (shell?.voiceStatus ?? null) !== null ? null : shell && engine.state === 'failed' ? (engine.isComing ? null : shell.voiceProblem) : ENGINE_BANNER[engine.state];
  const retryEngine = shell && engine.state === 'failed' ? shell.onTryVoiceAgain : engine.recheck;

  // Under the open chapters sheet it would be hidden; the sheet has its own line for it.
  const backButton = backPageText !== null && backOffer.isShown && <BackButton pageText={backPageText} onBack={goBack} onHeldChange={backOffer.setHeld} />;
  const bookmarkMessage = notes.message !== null && messageOffer.isShown && <BookmarkMessage key={notes.message.id} kind={notes.message.kind} onAddNote={openFromPanel(notes.addNote)} onUndo={notes.undo} onHeldChange={messageOffer.setHeld} />;
  const offers = (backButton || bookmarkMessage || hasNews) && !chapters.isSheetOpen ? <PillOffers isFloating={!panel.isOpen}>{backButton}{bookmarkMessage}{hasNews && <PlayerNews />}</PillOffers> : null;

  const noteCard = card !== null && (
    <ReaderNoteCard
      card={card}
      notes={notes}
      note={bookmarks.items.find((bookmark) => bookmark.sentenceId === card.sentenceId)?.note ?? null}
      text={cardText}
      pageText={cardText === undefined ? '' : formatPageMarker(pageLabelOf(cardText.pageIndex))}
      onFieldFocus={holdReading}
    />
  );

  return (
    <>
      <div className={chapters.railShown ? styles.besideRail : undefined} {...pressBeside}>
        <div className={styles.banners}>
          {engineMessage && <StatusBanner message={engineMessage} actions={<button type="button" className={controls.button} onClick={retryEngine}>Try again</button>} />}
          {bookmarks.problem && <StatusBanner message={bookmarks.problem} actions={<button type="button" className={controls.button} onClick={bookmarks.dismissProblem}>OK</button>} />}
          {leftNote && <StatusBanner message={leftNote.problem} actions={<button type="button" className={controls.button} onClick={() => notes.openLeftNote(leftNote)}>Open</button>} />}
          {leftElsewhere && <StatusBanner message={`In another book: ${leftElsewhere.problem}`} actions={<button type="button" className={controls.button} onClick={() => retryLeftNote(leftElsewhere)}>Save the note</button>} />}
          {playback?.placeProblem && <StatusBanner message={playback.placeProblem} actions={<button type="button" className={controls.button} onClick={playback.dismissPlaceProblem}>OK</button>} />}
          {playback !== null && playback.failure !== null && !isVoiceAway && (
            <StatusBanner message={voiceFailureText(playback.failure)} actions={<button type="button" className={controls.button} onClick={playback.play}>Try again</button>} />
          )}
        </div>
        <ReadingView
          document={document}
          isHeard={playback !== null}
          isBesidePanel={look.isOpen}
          activeSentenceId={readSentenceId}
          activeBlockIndex={playback?.currentBlockIndex ?? null}
          marked={textPress.marked}
          isPreparing={playback?.status === 'preparing'}
          neededBlocks={[place.blockIndex ?? 0, ...(isCardInText ? [cardText.blockIndex] : [])]}
          readAloud={place.readAloud}
          bookmarkMarks={marks}
          foundQuery={chapters.railShown || chapters.isSheetOpen ? search.answeredQuery : ''}
          foundHere={steps.shown}
          markers={markers}
          pageLabels={pageLabels}
          onPressBegins={textPress.began}
          onSentenceSelect={(sentenceId) => press({ sentenceId })}
          onPageSelect={setSeenPage}
          onSignPress={notes.press}
          onBlockSelect={(blockIndex) => press({ blockIndex })}
        >
          {isCardInText && noteCard}
        </ReadingView>
        {!isCardInText && noteCard}
      </div>
      {playback === null ? (
        !chapters.isSheetOpen && <ListenButton title={documentTitle(document)} onListen={() => listenHere(listeningStart(order, document.lastSentenceId))} focus={focus} offers={offers} />
      ) : (
        <ReaderPlayer
          document={document}
          playback={playback}
          speech={speech}
          panel={panel}
          chapters={chapters}
          sheetId={SHEET_ID}
          location={location}
          sentenceCount={sentenceCount}
          pageLabels={pageLabels}
          offers={offers}
          showBackToCurrent={!follow.isFollowing}
          onBackToCurrent={follow.resumeFollowing}
          onMove={move}
          onLibrary={onLibrary}
          focus={focus}
          onOpenChapters={openFromPanel(chapters.openChapters)}
          onFind={openFromPanel(chapters.openFind)}
          isBookmarked={isBookmarked}
          onBookmark={isBookmarked ? openFromPanel(pressBookmark) : pressBookmark}
          onSeePage={setSeenPage}
          onShowKeys={shell || hasNoKeys ? undefined : () => setShowsKeys(true)}
          onShowPausesAndWords={shell ? undefined : () => setShowsPausesAndWords(true)}
          shell={shell}
        />
      )}
      <ReaderLook stripSlot={lookSlot} isOpen={look.isOpen} closesWithEscape={!isCardInText} isRailShown={railShown} onOpen={openLook} onClose={look.close} />
      {showsKeys && <ModalDialog title="Keys" size="wide" onClose={() => setShowsKeys(false)}><KeysPanel isDesktop={false} /></ModalDialog>}
      {showsPausesAndWords && (
        <ModalDialog title="Pauses and words" size="wide" onClose={() => setShowsPausesAndWords(false)}>
          <div className={styles.pausesAndWords}><PausesRow voiceId={voiceThatReads(speech)} /><LectriceWords /></div>
        </ModalDialog>
      )}
      {seenPage !== null && <PageViewer documentId={document.id} firstPage={seenPage} pageCount={document.pageCount} pageLabelOf={pageLabelOf} onClose={closeViewer} />}
      <ReaderChapters
        sheetId={SHEET_ID}
        stripSlot={chaptersSlot}
        isHeard={playback !== null}
        chapters={chapters}
        bookTitle={document.title}
        toc={document.toc}
        tree={tree}
        sentenceCount={sentenceCount}
        currentSentenceId={place.sentenceId}
        location={location}
        pageLabelOf={pageLabelOf}
        search={search}
        steps={steps}
        bookmarks={bookmarks}
        bookmarkTexts={bookmarkTexts}
        onOpenNote={notes.openInDialog}
        backPageText={backPageText}
        onBack={goBack}
        onSelect={goTo}
        onSelectBookmark={selectBookmark}
      />
    </>
  );
};
