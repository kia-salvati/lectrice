const SECONDS_PER_MINUTE = 60;
const MINUTES_PER_HOUR = 60;

/** "under a minute left", "12 min left", "3 h 5 min left" */
export const formatTimeLeft = (seconds: number): string => {
  const minutes = Math.ceil(seconds / SECONDS_PER_MINUTE);
  if (minutes <= 1) return 'under a minute left';
  if (minutes < MINUTES_PER_HOUR) return `${minutes} min left`;
  const hours = Math.floor(minutes / MINUTES_PER_HOUR);
  return `${hours} h ${minutes % MINUTES_PER_HOUR} min left`;
};

/** Nobody listens longer than that in one go, so the time of day would say nothing. */
const CLOCK_UP_TO_MINUTES = 12 * MINUTES_PER_HOUR;

/** "3 h 59 min left · done at 23:40", for somebody who listens on from `now`. The time of day is now and the minutes that are shown. */
export const formatTimeLeftWithClock = (seconds: number, now: Date): string => {
  const minutes = Math.ceil(seconds / SECONDS_PER_MINUTE);
  const text = formatTimeLeft(seconds);
  return minutes > CLOCK_UP_TO_MINUTES ? text : `${text} · done at ${formatClock(new Date(now.getTime() + minutes * SECONDS_PER_MINUTE * 1000))}`;
};

const ROUGH_MINUTES = 5;

/** "22 min", "3 h 55 min", "4 h": over an hour in steps of five minutes, as nobody plans by the minute there. Null under a minute. */
export const formatRoughTime = (seconds: number): string | null => {
  const exact = Math.ceil(seconds / SECONDS_PER_MINUTE);
  if (exact <= 1) return null;
  if (exact < MINUTES_PER_HOUR) return `${exact} min`;
  const minutes = Math.round(exact / ROUGH_MINUTES) * ROUGH_MINUTES;
  const rest = minutes % MINUTES_PER_HOUR;
  return `${Math.floor(minutes / MINUTES_PER_HOUR)} h${rest === 0 ? '' : ` ${rest} min`}`;
};

const UNITS: ReadonlyArray<[Intl.RelativeTimeFormatUnit, number]> = [['year', 31_536_000], ['month', 2_592_000], ['week', 604_800], ['day', 86_400], ['hour', 3_600], ['minute', 60]];

const relative = new Intl.RelativeTimeFormat('en', { numeric: 'auto' });

/** "just now", "2 hours ago", "yesterday", "last week". `now` is passed in so the function stays pure. */
export const formatRelativeTime = (isoDate: string, now: Date): string => {
  const elapsedSeconds = (now.getTime() - new Date(isoDate).getTime()) / 1000;
  for (const [unit, size] of UNITS) {
    if (elapsedSeconds >= size) return relative.format(-Math.floor(elapsedSeconds / size), unit);
  }
  return 'just now';
};

/** "23:41" or "11:41 PM", as this computer writes it. */
export const formatClock = (time: Date): string => time.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
