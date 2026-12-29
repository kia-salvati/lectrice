import { ScrollBox } from '../ScrollBox/ScrollBox';
import { PopoverFrame } from './PopoverFrame';
import styles from './PlayerPopover.module.css';

interface PlayerPopoverProps {
  /** For aria-controls on the "more" button. */
  id: string;
  /** Where the reader is, and ways to go somewhere else. */
  place: React.ReactNode;
  /** How it sounds and looks. */
  sound: React.ReactNode;
  /** What is read, and the audiobook. */
  book: React.ReactNode;
  /** The last line, if there is one. */
  footer: React.ReactNode;
}

/** The ⋯ panel: one column in groups, with a line between them. */
export const PlayerPopover = ({ id, place, sound, book, footer }: PlayerPopoverProps) => (
  <PopoverFrame id={id} label="Player options">
    <ScrollBox className={styles.scrolling}>
      <div className={styles.group}>{place}</div>
      <div className={styles.group}>{sound}</div>
      <div className={styles.group}>{book}</div>
      {footer && <div className={styles.group}>{footer}</div>}
    </ScrollBox>
  </PopoverFrame>
);
