import controls from '../../styles/controls.module.css';
import { MAX_SPEED_PERCENT, MIN_SPEED_PERCENT, SPEED_SHORTCUTS, fasterSpeed, formatSpeed, slowerSpeed, speedAnnouncement } from '../../utils/speed';
import { useAnnounce } from '../Announcer/useAnnounce';
import { MinusIcon, PlusIcon } from '../icons/icons';
import { StepButton } from '../StepButton/StepButton';
import styles from './SpeedPicker.module.css';

interface SpeedPickerProps { percent: number; onChange: (percent: number) => void; }

/** − and + go one step; the menu between them has the known speeds and shows any other one that is set. */
export const SpeedPicker = ({ percent, onChange }: SpeedPickerProps) => {
  const announce = useAnnounce();
  const step = (next: number) => {
    onChange(next);
    announce(speedAnnouncement(next));
  };
  const isBetween = !SPEED_SHORTCUTS.includes(percent);
  return (
    <div className={styles.stepper} role="group" aria-label="Speed">
      <StepButton label="Slower" isRound isAtEnd={percent === MIN_SPEED_PERCENT} onPress={() => step(slowerSpeed(percent))}><MinusIcon /></StepButton>
      <select className={`${controls.select} ${styles.speeds}`} aria-label="Speed" value={percent} onChange={(event) => onChange(Number(event.target.value))}>
        {isBetween && <option value={percent} hidden>{formatSpeed(percent)}</option>}
        {SPEED_SHORTCUTS.map((shortcut) => <option key={shortcut} value={shortcut}>{formatSpeed(shortcut)}</option>)}
      </select>
      <StepButton label="Faster" isRound isAtEnd={percent === MAX_SPEED_PERCENT} onPress={() => step(fasterSpeed(percent))}><PlusIcon /></StepButton>
    </div>
  );
};
