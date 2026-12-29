import { useRef } from 'react';
import { roomOfListenButton, roomOfPlayer, useReservedRoom, useTakenRoom } from '../../hooks/reservedRoom';
import type { KeptFocus } from '../../hooks/useKeptFocus';
import controls from '../../styles/controls.module.css';
import { shortTitle } from '../../utils/shortTitle';
import { PlayIcon } from '../icons/icons';
import styles from './ListenButton.module.css';

interface ListenButtonProps {
  /** The whole name of the book on the screen. */
  title: string;
  onListen: () => void;
  /** Once pressed it makes way for the pill, and so does its focus. */
  focus: KeptFocus;
  /** The <PillOffers/> above it. */
  offers: React.ReactNode;
}

/** Between the button and the toasts above it. */
const GAP_PX = 8;
const heightOf = (part: HTMLElement): number => part.offsetHeight + GAP_PX;

/** 3.2 A: in a book that is only shown, the way to change over to it. It stands on the small player, which is the heard book's. */
export const ListenButton = ({ title, onListen, focus: { mainRef, onFocus, onBlur }, offers }: ListenButtonProps) => {
  const partRef = useRef<HTMLDivElement>(null);
  useTakenRoom(partRef, roomOfListenButton, heightOf);
  const abovePlayer = useReservedRoom(roomOfPlayer);
  const name = `Listen to ${title}`;
  return (
    <div ref={partRef} className={styles.part} style={abovePlayer > 0 ? { bottom: abovePlayer } : undefined} onFocus={onFocus} onBlur={onBlur}>
      <button type="button" ref={mainRef} className={`${controls.button} ${controls.primary} ${styles.listen}`} aria-label={name} title={name} onClick={onListen}>
        <PlayIcon size={18} />
        <span className={styles.fixed}>Listen to</span>
        <bdi className={styles.title}>{shortTitle(title)}</bdi>
      </button>
      {offers}
    </div>
  );
};
