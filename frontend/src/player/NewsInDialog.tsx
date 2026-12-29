import { PillOffers } from '../components/PillOffers/PillOffers';
import { roomOfPlayerInDialog, useReservedRoom } from '../hooks/reservedRoom';
import { PlayerNews } from './PlayerNews';
import { useHasNews } from './playerStore';
import styles from './PlayerNews.module.css';

/** The messages of a few seconds inside the open settings, above the small player there: under the dialog nobody sees them. `children`: what others tell, once the player has nothing to tell; there is little room. */
export const NewsInDialog = ({ children }: { children?: React.ReactNode }) => {
  const playerRoom = useReservedRoom(roomOfPlayerInDialog);
  const hasNews = useHasNews();
  return <div className={styles.inDialog} style={playerRoom > 0 ? { bottom: playerRoom } : undefined}><PillOffers isFloating={false}><PlayerNews />{!hasNews && children}</PillOffers></div>;
};
