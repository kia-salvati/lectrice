import { useEffect, useRef } from 'react';
import { useAnnounce } from '../components/Announcer/useAnnounce';
import { MESSAGE_MS } from '../config/constants';
import { useIsPillCovered } from '../hooks/openDialogs';
import { useGoesAfter } from '../hooks/useGoesAfter';
import { documentTitle } from '../utils/documentTitle';
import { waitsSpokenText } from '../utils/leftBookText';
import { playerMessageText } from '../utils/playerMessageText';
import { dismissMessage, dismissWaiting, usePlayer } from './playerStore';

const WAITING_MS = 10_000;

/** What the player has to tell, whatever is on the screen: read out once, and gone after some seconds. `PlayerNews` draws it. */
export const useNews = (): void => {
  const announce = useAnnounce();
  const message = usePlayer((player) => player.message);
  const waiting = usePlayer((player) => player.waiting);
  const isPointedAt = usePlayer((player) => player.isNewsHeld);
  const isHeld = useIsPillCovered() || isPointedAt;

  const saidRef = useRef({ message: 0, waiting: 0 });
  useEffect(() => {
    const said = saidRef.current;
    const texts: string[] = [];
    if (waiting !== null && waiting.id !== said.waiting) texts.push(`${waitsSpokenText(documentTitle(waiting.document), waiting.pageLabel)}. You can go back to it.`);
    if (message !== null && message.id !== said.message) texts.push(playerMessageText(message.kind));
    if (texts.length === 0) return;
    saidRef.current = { message: message?.id ?? said.message, waiting: waiting?.id ?? said.waiting };
    announce(texts.join(' '));
  }, [announce, message, waiting]);

  useGoesAfter(message?.id ?? null, MESSAGE_MS, isHeld, () => message && dismissMessage(message.id));
  useGoesAfter(waiting?.id ?? null, WAITING_MS, isHeld, dismissWaiting);
};
