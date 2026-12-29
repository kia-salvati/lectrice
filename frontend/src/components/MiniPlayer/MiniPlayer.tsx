import { Fragment, useEffect, useRef } from 'react';
import controls from '../../styles/controls.module.css';
import { roomOfPlayerInDialog, useReservedRoom } from '../../hooks/reservedRoom';
import type { KeptFocus } from '../../hooks/useKeptFocus';
import type { PlayerState, StatusPart } from '../../utils/playerStatus';
import type { SleepPart } from '../../utils/sleepText';
import { ListIcon, LocateIcon, MoonIcon, MoreIcon, NextIcon, PauseIcon, PlayIcon, PrevIcon, WaitIcon } from '../icons/icons';
import styles from './MiniPlayer.module.css';

interface MiniPlayerProps {
  playerState: PlayerState;
  /** Without an engine Play has it loaded again; else it does nothing then. */
  canBringVoice: boolean;
  /** Joined with " · "; only a part that shrinks gets the ellipsis. */
  statusParts: readonly StatusPart[];
  /** The running sleep timer. Beside the status, not in it: a screen reader would say the whole status every minute. */
  sleep: SleepPart | null;
  canGoBack: boolean;
  canGoForward: boolean;
  /** Auto-scroll was interrupted by the reader; offer a way back. */
  showBackToCurrent: boolean;
  onTogglePlay: () => void;
  /** Of a finished book: these two take the place of the three buttons. */
  onStartAgain: () => void;
  onLibrary: () => void;
  focus: KeptFocus;
  onPrevious: () => void;
  onNext: () => void;
  onBackToCurrent: () => void;
  /** The <PillOffers/>, above the pill while the panel is closed. */
  offers: React.ReactNode;
  /** The <PlayerPopover/>. The page owns whether it is open, since opening the chapters closes it. */
  popover: React.ReactNode;
  popoverId: string;
  isPopoverOpen: boolean;
  onPopoverOpenChange: (open: boolean) => void;
  /** The chapters button: hidden while the rail shows the chapters already. */
  showChaptersButton: boolean;
  isChaptersOpen: boolean;
  chaptersPanelId: string;
  onToggleChapters: () => void;
}

interface PlayButtonLook { icon: React.ReactNode; label: string; busy: boolean; disabled: boolean; }

const PLAY_BUTTON: Record<PlayerState, PlayButtonLook> = {
  playing: { icon: <PauseIcon />, label: 'Pause', busy: false, disabled: false },
  preparing: { icon: <WaitIcon />, label: 'Preparing audio', busy: true, disabled: false },
  paused: { icon: <PlayIcon />, label: 'Play', busy: false, disabled: false },
  ended: { icon: <PlayIcon />, label: 'Play', busy: false, disabled: false },
  engineFailed: { icon: <PlayIcon />, label: 'Play', busy: false, disabled: true },
};

const STATUS_CLASS: Record<PlayerState, string> = {
  playing: styles.status,
  preparing: `${styles.status} ${styles.prep}`,
  paused: styles.status,
  ended: styles.status,
  engineFailed: styles.status,
};

const pillButton = `${controls.iconButton} ${styles.pillButton}`;

export const MiniPlayer = ({ playerState, canBringVoice, statusParts, sleep, canGoBack, canGoForward, showBackToCurrent, onTogglePlay, onStartAgain, onLibrary, focus: { mainRef, onFocus, onBlur }, onPrevious, onNext, onBackToCurrent, offers, popover, popoverId, isPopoverOpen, onPopoverOpenChange, showChaptersButton, isChaptersOpen, chaptersPanelId, onToggleChapters }: MiniPlayerProps) => {
  const pillRef = useRef<HTMLDivElement>(null);
  const moreButtonRef = useRef<HTMLButtonElement>(null);
  const play = PLAY_BUTTON[playerState];
  const isFinished = playerState === 'ended';
  /** The settings have a player of their own while they are open. */
  const isUnderDialog = useReservedRoom(roomOfPlayerInDialog) > 0;
  const look = `${styles.pill}${isFinished ? ` ${styles.finished}` : ''}${isUnderDialog ? ` ${styles.unseen}` : ''}`;

  // A disclosure, not a modal: Escape or a click outside closes it; focus is never trapped.
  useEffect(() => {
    if (!isPopoverOpen) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      // An Escape a modal dialog over the reader took closes only that dialog.
      if (event.key !== 'Escape' || event.defaultPrevented || document.querySelector('dialog:modal')) return;
      onPopoverOpenChange(false);
      moreButtonRef.current?.focus();
    };
    const handlePointerDown = (event: PointerEvent) => {
      if (event.target instanceof Node && !pillRef.current?.contains(event.target)) onPopoverOpenChange(false);
    };
    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('pointerdown', handlePointerDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('pointerdown', handlePointerDown);
    };
  }, [isPopoverOpen, onPopoverOpenChange]);

  return (
    <div className={look} ref={pillRef} onFocus={onFocus} onBlur={onBlur}>
      {!isFinished && (
        <>
          <button type="button" className={pillButton} aria-label="Previous sentence" disabled={!canGoBack} onClick={onPrevious}><PrevIcon /></button>
          <button type="button" ref={mainRef} className={`${controls.iconButton} ${controls.play} ${styles.pillPlay}`} aria-label={play.label} aria-busy={play.busy} disabled={play.disabled && !canBringVoice} onClick={onTogglePlay}>{play.icon}</button>
          <button type="button" className={pillButton} aria-label="Next sentence" disabled={!canGoForward} onClick={onNext}><NextIcon /></button>
        </>
      )}
      <span role="status" className={STATUS_CLASS[playerState]}>
        {statusParts.map((part, at) => (
          <Fragment key={at}>
            {at > 0 && <span className={styles.separator} aria-hidden="true">·</span>}
            <span className={part.shrinks ? styles.shrinks : styles.fixed}>{part.text}</span>
          </Fragment>
        ))}
      </span>
      {isFinished && (
        <>
          <button type="button" ref={mainRef} className={controls.button} onClick={onStartAgain}>Start again</button>
          <button type="button" className={controls.button} onClick={onLibrary}>Library</button>
        </>
      )}
      {sleep && <span className={styles.sleep} role="img" aria-label={sleep.spoken}><MoonIcon />{sleep.text}</span>}
      {showBackToCurrent && <button type="button" className={pillButton} aria-label="Scroll to the current sentence" onClick={onBackToCurrent}><LocateIcon /></button>}
      {showChaptersButton && <button type="button" className={pillButton} aria-label="Chapters" aria-expanded={isChaptersOpen} aria-controls={chaptersPanelId} data-chapters-trigger onClick={onToggleChapters}><ListIcon /></button>}
      <button type="button" ref={moreButtonRef} className={pillButton} aria-label="More controls" aria-expanded={isPopoverOpen} aria-controls={popoverId} onClick={() => onPopoverOpenChange(!isPopoverOpen)}><MoreIcon /></button>
      {isPopoverOpen ? popover : offers}
    </div>
  );
};
