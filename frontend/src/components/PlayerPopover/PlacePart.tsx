import { BookmarkIcon, FindIcon, ListIcon, PageIcon } from '../icons/icons';
import { ProgressSlider } from '../ProgressSlider/ProgressSlider';
import styles from './PlacePart.module.css';

interface PlacePartProps {
  /** The <PillOffers/>, on top: the slider under them stays where it is when they come and go. */
  offers: React.ReactNode;
  position: number;
  playableCount: number;
  /** aria-valuetext: 'Sentence 120 of 7,939, page 37' */
  positionText: string;
  /** The <TimeLeft/>. */
  timeLeft: React.ReactNode;
  onSeek: (position: number) => void;
  /** The <ChapterLine/>; null before the first chapter or in a book without any. */
  chapterSection: React.ReactNode;
  /** 'Page 37 · PDF page 61 of 429' */
  locationText: string;
  onOpenChapters: () => void;
  onFind: () => void;
  /** The current sentence has a bookmark. */
  isBookmarked: boolean;
  /** Saves it, or opens its card. */
  onBookmark: () => void;
  /** The current sentence's page as the PDF shows it. */
  onSeePage: () => void;
}

/** `isOn` only for one that shows a state. */
const Tile = ({ icon, label, isOn, onPress }: { icon: React.ReactNode; label: string; isOn?: boolean; onPress: () => void }) => (
  <button type="button" className={isOn ? `${styles.tile} ${styles.on}` : styles.tile} aria-pressed={isOn} onClick={onPress}>{icon}<span>{label}</span></button>
);

/** Where the reader is: the slider, the chapter and page, and a row of tiles that share the width between them. */
export const PlacePart = ({ offers, position, playableCount, positionText, timeLeft, onSeek, chapterSection, locationText, onOpenChapters, onFind, isBookmarked, onBookmark, onSeePage }: PlacePartProps) => (
  <>
    {offers}
    <div className={styles.slider}>
      <ProgressSlider position={position} max={playableCount - 1} valueText={positionText} onSeek={onSeek} />
      <span className={styles.muted}>{timeLeft}</span>
    </div>
    <div className={styles.where}>
      {chapterSection}
      <span className={styles.location}>{locationText}</span>
    </div>
    <div className={styles.tiles}>
      <Tile icon={<ListIcon />} label="Chapters" onPress={onOpenChapters} />
      <Tile icon={<FindIcon />} label="Find" onPress={onFind} />
      <Tile icon={<BookmarkIcon isFilled={isBookmarked} />} label="Bookmark" isOn={isBookmarked} onPress={onBookmark} />
      <Tile icon={<PageIcon />} label="See page" onPress={onSeePage} />
    </div>
  </>
);
