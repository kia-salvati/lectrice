import controls from '../../styles/controls.module.css';
import { BackArrowIcon } from '../icons/icons';
import { ScrollBox } from '../ScrollBox/ScrollBox';
import styles from './PlayerPopover.module.css';
import { PopoverFrame } from './PopoverFrame';

interface VoicesPopoverProps {
  id: string;
  /** The <PillOffers/>, as in the panel. */
  offers: React.ReactNode;
  /** Back to the panel, which is what Escape does here, too. */
  onBack: () => void;
  /** The <VoiceList/>. */
  children: React.ReactNode;
}

/** The voices, in place of the ⋯ panel. */
export const VoicesPopover = ({ id, offers, onBack, children }: VoicesPopoverProps) => (
  <PopoverFrame
    id={id}
    label="Voices"
    onKeyDown={(event) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      onBack();
    }}
  >
    <div className={styles.head}>
      <button type="button" className={`${controls.iconButton} ${styles.back}`} aria-label="Back to the player options" title="Back" onClick={onBack}><BackArrowIcon /></button>
      <h2>Voice</h2>
      {offers}
    </div>
    <ScrollBox className={styles.list}>{children}</ScrollBox>
  </PopoverFrame>
);
