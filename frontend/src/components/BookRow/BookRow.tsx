import controls from '../../styles/controls.module.css';
import { CheckIcon, PauseIcon, PlayIcon, WaitIcon } from '../icons/icons';
import { PlayingBars } from '../PlayingBars/PlayingBars';
import styles from './BookRow.module.css';

/** `opening`: its text is on its way to the player. */
export type BookSound = 'none' | 'opening' | 'preparing' | 'playing' | 'paused';

export interface BookRowProps {
  rowRef?: React.Ref<HTMLLIElement>;
  title: string;
  href: string;
  /** "589 pages · 3 h 55 min left" */
  facts: string;
  /** "New", "34 %", "Finished" */
  word: string;
  isFinished: boolean;
  /** Null: no bar. */
  percent: number | null;
  sound: BookSound;
  /** ▶ was pressed and it didn't work. */
  problem: string | null;
  onPlay: () => void;
  /** The <BookMenu/>. */
  menu: React.ReactNode;
}

const PLAY_LABEL: Record<BookSound, (title: string) => string> = {
  none: (title) => `Play “${title}”`,
  paused: (title) => `Play “${title}”`,
  playing: (title) => `Pause “${title}”`,
  preparing: (title) => `Pause “${title}”`,
  opening: (title) => `Stop opening “${title}”`,
};

const playIcon = (sound: BookSound) => {
  if (sound === 'opening' || sound === 'preparing') return <WaitIcon size={18} />;
  return sound === 'playing' ? <PauseIcon size={18} /> : <PlayIcon size={18} />;
};

/** One book of the library: ▶, the way to its page, and "⋯". */
export const BookRow = ({ rowRef, title, href, facts, word, isFinished, percent, sound, problem, onPlay, menu }: BookRowProps) => {
  const isHeard = sound !== 'none' && sound !== 'opening';
  return (
    <li ref={rowRef} className={isHeard ? `${styles.item} ${styles.heard}` : styles.item}>
      <button
        type="button"
        className={`${controls.iconButton} ${styles.play} ${isHeard ? styles.playHeard : ''}`}
        aria-label={PLAY_LABEL[sound](title)}
        aria-busy={sound === 'opening' || sound === 'preparing'}
        // The second press of a double-click would take the first one back.
        onClick={(event) => {
          if (event.detail <= 1) onPlay();
        }}
      >
        {playIcon(sound)}
      </button>
      <a className={styles.row} href={href}>
        <span className={styles.main}>
          <span className={styles.name}>{sound === 'playing' && <span className={styles.bars}><PlayingBars /></span>}<bdi className={styles.title}>{title}</bdi></span>
          <span className={styles.meta}>{facts}</span>
        </span>
        <span className={styles.side}>
          <span className={isFinished ? `${styles.word} ${styles.finished}` : styles.word}>{isFinished && <CheckIcon />}{word}</span>
          {percent !== null && <span className={styles.track} aria-hidden="true"><span className={styles.fill} style={{ width: `${percent}%` }} /></span>}
        </span>
      </a>
      {menu}
      {problem !== null && <p className={styles.problem} role="alert">{problem}</p>}
    </li>
  );
};
