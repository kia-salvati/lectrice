import { useEffect } from 'react';
import { CheckIcon, InfoIcon } from '../components/icons/icons';
import { PillAction, PillMessage } from '../components/PillMessage/PillMessage';
import { documentTitle } from '../utils/documentTitle';
import { waitsSpokenText, waitsText } from '../utils/leftBookText';
import { playerMessageText } from '../utils/playerMessageText';
import { shortTitle } from '../utils/shortTitle';
import { goBackToWaiting, holdNews, usePlayer } from './playerStore';
import styles from './PlayerNews.module.css';

/** What the player has to tell, among the `<PillOffers/>` of whatever is on the screen. `HeardBook` has it read out and takes it away again. */
export const PlayerNews = () => {
  const message = usePlayer((player) => player.message);
  const waiting = usePlayer((player) => player.waiting);
  // Gone or moved, it can't tell that the pointer has left it.
  useEffect(() => () => holdNews(false), [message?.id, waiting?.id]);

  return (
    <>
      {waiting !== null && (
        <PillMessage key={waiting.id} icon={<CheckIcon size={16} />} label={waitsSpokenText(documentTitle(waiting.document), waiting.pageLabel)} actions={<PillAction onPress={goBackToWaiting}>Go back to it</PillAction>} onHeldChange={holdNews}>
          <span className={styles.waits}><bdi className={styles.title} title={documentTitle(waiting.document)}>{shortTitle(documentTitle(waiting.document))}</bdi> <span>{waitsText(waiting.pageLabel)}</span></span>
        </PillMessage>
      )}
      {message !== null && <PillMessage key={message.id} icon={<InfoIcon size={16} />} label={playerMessageText(message.kind)} onHeldChange={holdNews} />}
    </>
  );
};
