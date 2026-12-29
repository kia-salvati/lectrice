import { useNow } from '../../hooks/useNow';
import { formatTimeLeftWithClock } from '../../utils/time';

/** While the book is paused, the time it would be done at moves on with the clock. */
const LOOK_EVERY_MS = 10_000;

interface TimeLeftProps {
  /** At the speed and the pauses that are set. */
  seconds: number;
  isFinished: boolean;
}

/** "3 h 59 min left · done at 23:40" */
export const TimeLeft = ({ seconds, isFinished }: TimeLeftProps) => {
  const now = useNow(LOOK_EVERY_MS);
  return isFinished ? 'Finished' : formatTimeLeftWithClock(seconds, new Date(now));
};
