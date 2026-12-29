import { volumeSetting } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import { MAX_VOLUME_PERCENT, MIN_VOLUME_PERCENT, VOLUME_STEP_PERCENT } from '../../utils/volume';
import { SpeakerIcon } from '../icons/icons';
import styles from './VolumeSlider.module.css';

/** The voice's own volume, on this computer only. What is heard changes at once. */
export const VolumeSlider = () => {
  const [percent, setPercent] = useStoredSetting(volumeSetting);
  return (
    <div className={styles.volume}>
      <SpeakerIcon />
      <input
        type="range"
        className={styles.range}
        min={MIN_VOLUME_PERCENT}
        max={MAX_VOLUME_PERCENT}
        step={VOLUME_STEP_PERCENT}
        value={percent}
        aria-label="Volume"
        aria-valuetext={`${percent} %`}
        title={`${percent} %`}
        onChange={(event) => setPercent(Number(event.target.value))}
      />
    </div>
  );
};
