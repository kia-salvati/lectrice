import type { SleepTimer } from '../../hooks/useSleepTimer';
import controls from '../../styles/controls.module.css';
import { MAX_SLEEP_MINUTES, SLEEP_ADDED_MINUTES, SLEEP_MINUTES, sleepAfterPress } from '../../utils/sleepTimer';
import type { SleepChoice, SleepPress } from '../../utils/sleepTimer';
import { endOfChapterText, sleepAnnouncement, sleepMinutesText, sleepNoteText, sleepValueText } from '../../utils/sleepText';
import { useAnnounce } from '../Announcer/useAnnounce';
import { MinusIcon, PlusIcon } from '../icons/icons';
import { StepButton } from '../StepButton/StepButton';
import styles from './SleepPicker.module.css';

interface SleepPickerProps {
  timer: SleepTimer;
  isPlaying: boolean;
}

const CHOICES: readonly SleepChoice[] = ['off', ...SLEEP_MINUTES, 'chapter'];
/** What a running timer says stands in the closed menu only, so picking its minutes again starts them anew. */
const RUNNING = 'running';

/** − and + go to the next five minutes, "+15 min" adds to what is left; the menu between them has the usual times and shows what is left. */
export const SleepPicker = ({ timer, isPlaying }: SleepPickerProps) => {
  const { choice, chapter, minutesLeft, choose } = timer;
  const announce = useAnnounce();
  const press = (button: SleepPress) => {
    const next = sleepAfterPress(minutesLeft, button);
    choose(next);
    announce(sleepAnnouncement(next));
  };
  const isLongest = minutesLeft === MAX_SLEEP_MINUTES;
  return (
    <div className={styles.stepper} role="group" aria-label="Sleep timer">
      <StepButton label="Shorter" isRound isAtEnd={choice === 'off'} onPress={() => press('less')}><MinusIcon /></StepButton>
      <select
        className={`${controls.select} ${styles.times}`}
        aria-label="Sleep timer"
        title={sleepNoteText(timer, isPlaying)}
        value={choice === 'off' ? choice : RUNNING}
        onChange={(event) => {
          const picked = CHOICES.find((candidate) => String(candidate) === event.target.value);
          if (picked !== undefined) choose(picked);
        }}
      >
        {choice !== 'off' && <option value={RUNNING} hidden>{sleepValueText(timer)}</option>}
        <option value="off">Off</option>
        {SLEEP_MINUTES.map((minutes) => <option key={minutes} value={minutes}>{sleepMinutesText(minutes)}</option>)}
        <option value="chapter" disabled={chapter === null}>{endOfChapterText(chapter)}</option>
      </select>
      <StepButton label="Longer" isRound isAtEnd={isLongest} onPress={() => press('more')}><PlusIcon /></StepButton>
      <StepButton isAtEnd={isLongest} onPress={() => press('add')}>+{SLEEP_ADDED_MINUTES} min</StepButton>
    </div>
  );
};
