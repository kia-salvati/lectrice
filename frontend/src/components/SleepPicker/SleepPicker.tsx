import type { SleepTimer } from '../../hooks/useSleepTimer';
import controls from '../../styles/controls.module.css';
import { SLEEP_MINUTES } from '../../utils/sleepTimer';
import type { SleepChoice } from '../../utils/sleepTimer';
import { endOfChapterText, sleepLineText, sleepMinutesText } from '../../utils/sleepText';

interface SleepPickerProps {
  timer: SleepTimer;
  /** While it plays, the clock time it stops at is known; paused, only how much is left. */
  isPlaying: boolean;
}

const CHOICES: readonly SleepChoice[] = ['off', ...SLEEP_MINUTES, 'chapter'];
/** What a running timer says stands in the closed menu only, so picking its minutes again starts them anew. */
const RUNNING = 'running';

export const SleepPicker = ({ timer, isPlaying }: SleepPickerProps) => {
  const { choice, chapter } = timer;
  const isCounting = typeof choice === 'number';
  return (
    <select
      className={controls.select}
      aria-label="Sleep timer"
      value={isCounting ? RUNNING : choice}
      onChange={(event) => {
        const picked = CHOICES.find((candidate) => String(candidate) === event.target.value);
        if (picked !== undefined) timer.choose(picked);
      }}
    >
      {isCounting && <option value={RUNNING} hidden>{sleepLineText(timer, isPlaying)}</option>}
      <option value="off">Off</option>
      {SLEEP_MINUTES.map((minutes) => <option key={minutes} value={minutes}>{sleepMinutesText(minutes)}</option>)}
      <option value="chapter" disabled={chapter === null}>{endOfChapterText(chapter)}</option>
    </select>
  );
};
