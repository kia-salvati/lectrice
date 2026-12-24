import { textSizeSetting } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import { isLargestText, isSmallestText, largerText, smallerText, textSizeName } from '../../utils/textSize';
import { useAnnounce } from '../Announcer/useAnnounce';
import { StepButton } from '../StepButton/StepButton';
import styles from './TextSizePicker.module.css';

/** A−, the size's name, A+. The text changes at once, wherever this stands. */
export const TextSizePicker = () => {
  const announce = useAnnounce();
  const [size, setSize] = useStoredSetting(textSizeSetting);
  const step = (next: number) => {
    setSize(next);
    announce(`Text size: ${textSizeName(next)}`);
  };
  return (
    <div className={styles.picker} role="group" aria-label="Text size">
      <StepButton label="Smaller text" isAtEnd={isSmallestText(size)} onPress={() => step(smallerText(size))}><span className={styles.small}>A−</span></StepButton>
      <span className={styles.name}>{textSizeName(size)}</span>
      <StepButton label="Larger text" isAtEnd={isLargestText(size)} onPress={() => step(largerText(size))}><span className={styles.large}>A+</span></StepButton>
    </div>
  );
};
