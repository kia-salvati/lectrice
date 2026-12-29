import { memo, useEffect, useRef } from 'react';
import { BookMenu } from '../../components/BookMenu/BookMenu';
import { BookRow } from '../../components/BookRow/BookRow';
import type { BookSound } from '../../components/BookRow/BookRow';
import { routeHref } from '../../config/routes';
import type { ComingBook } from '../../player/playerStore';
import { usePlayer } from '../../player/playerStore';
import type { DocumentId, DocumentSummary, ReadAloud } from '../../types/document';
import { bookFacts, bookProgress, progressTime, progressWord } from '../../utils/bookProgress';
import type { BookProgress } from '../../utils/bookProgress';
import { documentTitle } from '../../utils/documentTitle';
import { percentRead } from '../../utils/progress';
import type { PlaybackStatus } from '../../utils/playerStatus';
import type { Pace } from '../../utils/timeLeft';
import { openProblem } from '../ReaderPage/openProblem';

/** What a row can ask for. The functions stay the same, so a row is drawn again only for its own news. */
export interface BookActions {
  onPlay: (book: DocumentSummary, sound: BookSound, isFinished: boolean) => void;
  onRename: (book: DocumentSummary) => void;
  onMakeAudiobook?: (book: DocumentSummary) => void;
  onRemove?: (book: DocumentSummary) => void;
  /** It is on the screen, and nobody has counted yet how much there is to hear. */
  onUncountedSeen: (documentId: DocumentId) => void;
}

interface LibraryBookRowProps {
  book: DocumentSummary;
  /** When the list was read. */
  now: Date;
  readAloud: ReadAloud;
  pauses: Pace['pauses'];
  rate: number;
  actions: BookActions;
}

type Player = Parameters<Parameters<typeof usePlayer>[0]>[0];

const SOUND: Record<PlaybackStatus, BookSound> = { playing: 'playing', preparing: 'preparing', paused: 'paused', ended: 'paused' };

/** It is in the player because somebody listened to it, not only because it was opened. */
const isHeard = ({ heard, wasPlayed }: Player, id: DocumentId): boolean => heard?.document.id === id && (wasPlayed || heard.start !== null);
const soundOf = (player: Player, id: DocumentId): BookSound => {
  if (player.coming?.documentId === id && player.coming.phase !== 'failed') return 'opening';
  if (!isHeard(player, id)) return 'none';
  return player.playback === null ? 'preparing' : SOUND[player.playback.status];
};
/** Where the book is by now: the list was read before that. */
const liveProgress = ({ playback }: Player, sentenceCount: number): BookProgress | null => {
  if (playback === null) return null;
  // Paused at the last sentence counts as finished, as the server says it.
  const isAtEnd = playback.status === 'ended' || (playback.status === 'paused' && playback.position >= playback.playableCount - 1);
  if (isAtEnd) return { state: 'finished' };
  const percent = percentRead(playback.currentSentenceId, sentenceCount);
  return percent === null ? null : { state: 'started', percent, seconds: playback.secondsLeft };
};

const comingText = ({ phase, error }: ComingBook): { facts: string | null; problem: string | null } => {
  if (phase !== 'failed') return { facts: phase === 'updating' ? 'Updating this book. It can take up to a minute.' : 'Opening…', problem: null };
  const { title, text } = openProblem(error);
  return { facts: null, problem: `${title}. ${text}` };
};

const useSeenOnce = (rowRef: React.RefObject<HTMLLIElement | null>, isWanted: boolean, onSeen: () => void): void => {
  const onSeenRef = useRef(onSeen);
  useEffect(() => {
    onSeenRef.current = onSeen;
  });
  useEffect(() => {
    if (!isWanted || !rowRef.current) return;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some(({ isIntersecting }) => isIntersecting)) return;
      observer.disconnect();
      onSeenRef.current();
    });
    observer.observe(rowRef.current);
    return () => observer.disconnect();
  }, [rowRef, isWanted]);
};

/** A book in the library as the server knows it, and as the player has it if it is the one that is heard. The player's news come as plain words and numbers: a new sentence draws nothing unless one of them is another. */
export const LibraryBookRow = memo(({ book, now, readAloud, pauses, rate, actions }: LibraryBookRowProps) => {
  const { id, sentenceCount } = book;
  const rowRef = useRef<HTMLLIElement>(null);
  const known = bookProgress(book, readAloud, { pauses, rate });
  const progressIn = (player: Player): BookProgress => (isHeard(player, id) ? liveProgress(player, sentenceCount) : null) ?? known;

  const sound = usePlayer((player) => soundOf(player, id));
  const word = usePlayer((player) => progressWord(progressIn(player)));
  const timeText = usePlayer((player) => progressTime(progressIn(player)));
  const state = usePlayer((player) => progressIn(player).state);
  const percent = usePlayer((player) => {
    const progress = progressIn(player);
    return progress.state === 'started' ? progress.percent : null;
  });
  const coming = usePlayer((player) => (player.coming?.documentId === id ? player.coming : null));
  useSeenOnce(rowRef, book.reading === null, () => actions.onUncountedSeen(id));

  const { facts, problem } = coming === null ? { facts: null, problem: null } : comingText(coming);
  const title = documentTitle(book);
  const { onMakeAudiobook, onRemove } = actions;
  return (
    <BookRow
      rowRef={rowRef}
      title={title}
      href={routeHref({ name: 'reader', documentId: id })}
      facts={facts ?? bookFacts(book, timeText, now)}
      word={word}
      isFinished={state === 'finished'}
      percent={percent}
      sound={sound}
      problem={problem}
      onPlay={() => actions.onPlay(book, sound, state === 'finished')}
      menu={<BookMenu title={title} onRename={() => actions.onRename(book)} onMakeAudiobook={onMakeAudiobook && (() => onMakeAudiobook(book))} onRemove={onRemove && (() => onRemove(book))} />}
    />
  );
});
