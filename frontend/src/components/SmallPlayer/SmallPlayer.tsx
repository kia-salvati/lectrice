import { Fragment, useRef } from 'react';
import { roomOfPlayer, roomOfPlayerInDialog, useReservedRoom, useTakenRoom } from '../../hooks/reservedRoom';
import { useKeptFocus } from '../../hooks/useKeptFocus';
import controls from '../../styles/controls.module.css';
import type { SleepPart } from '../../utils/sleepText';
import type { SmallPlayer as Shown, SmallPlayerButton } from '../../utils/smallPlayer';
import { MoonIcon, NextIcon, PauseIcon, PlayIcon, PrevIcon, WaitIcon } from '../icons/icons';
import { PlayingBars } from '../PlayingBars/PlayingBars';
import styles from './SmallPlayer.module.css';

interface SmallPlayerProps {
  shown: Shown;
  /** The running sleep timer. */
  sleep: SleepPart | null;
  canGoBack: boolean;
  canGoForward: boolean;
  /** Inside an open dialog; the one under it isn't seen meanwhile. */
  isInDialog: boolean;
  onTogglePlay: () => void;
  onPrevious: () => void;
  onNext: () => void;
  onStartAgain: () => void;
  onLibrary: () => void;
  /** A press on the name. */
  onOpenBook: () => void;
  /** The <PillOffers/> above it. */
  offers?: React.ReactNode;
}

/** Between the player and what ends above it. */
const GAP_PX = 8;
const roomUpTo = (player: HTMLElement): number => Math.ceil(window.innerHeight - player.getBoundingClientRect().top) + GAP_PX;

const stepButton = `${controls.iconButton} ${styles.step}`;

/** The reader's pill on every other screen: the same place and buttons, and the name of the book that is heard. */
export const SmallPlayer = ({ shown, sleep, canGoBack, canGoForward, isInDialog, onTogglePlay, onPrevious, onNext, onStartAgain, onLibrary, onOpenBook, offers }: SmallPlayerProps) => {
  const { state, words, leadsTo, stateText, buttons } = shown;
  const playerRef = useRef<HTMLDivElement>(null);
  useTakenRoom(playerRef, isInDialog ? roomOfPlayerInDialog : roomOfPlayer, roomUpTo);
  const isUnderDialog = useReservedRoom(roomOfPlayerInDialog) > 0 && !isInDialog;
  const has = (button: SmallPlayerButton) => buttons.includes(button);
  const isPreparing = state === 'preparing';
  const { mainRef, onFocus, onBlur } = useKeptFocus(buttons.join());

  return (
    <div ref={playerRef} className={isUnderDialog ? `${styles.player} ${styles.unseen}` : styles.player} role="group" aria-label="Player" onFocus={onFocus} onBlur={onBlur}>
      {has('previous') && <button type="button" className={stepButton} aria-label="Previous sentence" aria-disabled={!canGoBack} onClick={canGoBack ? onPrevious : undefined}><PrevIcon /></button>}
      {(has('play') || has('pause')) && (
        <button type="button" ref={mainRef} className={`${controls.iconButton} ${controls.play} ${styles.play}`} aria-label={has('pause') ? 'Pause' : 'Play'} aria-busy={isPreparing} onClick={onTogglePlay}>
          {isPreparing ? <WaitIcon /> : has('pause') ? <PauseIcon /> : <PlayIcon />}
        </button>
      )}
      {has('next') && <button type="button" className={stepButton} aria-label="Next sentence" aria-disabled={!canGoForward} onClick={canGoForward ? onNext : undefined}><NextIcon /></button>}
      <button type="button" ref={state === 'stopped' ? mainRef : undefined} className={isPreparing || state === 'stopped' ? `${styles.words} ${styles.strong}` : styles.words} aria-label={leadsTo} title={leadsTo} onClick={onOpenBook}>
        {state === 'playing' && <span className={styles.bars}><PlayingBars /></span>}
        {words.map(({ text, shrinks }, at) => (
          <Fragment key={at}>
            {at > 0 && <span className={styles.separator}>·</span>}
            {shrinks ? <bdi className={styles.name}>{text}</bdi> : <span className={styles.fixed}>{text}</span>}
          </Fragment>
        ))}
      </button>
      {sleep && <span className={styles.sleep} role="img" aria-label={sleep.spoken}><MoonIcon />{sleep.text}</span>}
      {has('startAgain') && (
        <span className={styles.finished}>
          <button type="button" ref={mainRef} className={controls.button} onClick={onStartAgain}>Start again</button>
          {has('library') && <button type="button" className={controls.button} onClick={onLibrary}>Library</button>}
        </span>
      )}
      <span className={styles.srOnly} role="status">{stateText}</span>
      {offers}
    </div>
  );
};
