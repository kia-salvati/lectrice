import type { SleepTimer } from '../../hooks/useSleepTimer';
import controls from '../../styles/controls.module.css';
import type { VoiceGroup } from '../../utils/voices';
import { SleepPicker } from '../SleepPicker/SleepPicker';
import { SpeedPicker } from '../SpeedPicker/SpeedPicker';
import { TextSizePicker } from '../TextSizePicker/TextSizePicker';
import { VoicePicker } from '../VoicePicker/VoicePicker';
import styles from './SoundPart.module.css';

interface SoundPartProps {
  speedPercent: number;
  onSpeedChange: (percent: number) => void;
  voiceGroups: VoiceGroup[];
  voiceId: string;
  voicesAvailable: boolean;
  /** The voice list didn't load: a line under the menu offers `onRetryVoices`. */
  voicesFailed: boolean;
  onRetryVoices: () => void;
  onVoiceChange: (voiceId: string) => void;
  /** Shown in place of the Voice menu while no voice is installed (desktop). */
  noVoiceNotice?: React.ReactNode;
  /** The voice model in use, where the shell knows it (desktop). */
  voiceModelName: string | null;
  sleep: SleepTimer;
  isPlaying: boolean;
}

/** The control names itself for a screen reader. */
const SettingLine = ({ name, children }: { name: string; children: React.ReactNode }) => <div className={styles.line}><span aria-hidden="true">{name}</span>{children}</div>;

/** How the reading sounds and looks: one line per setting, its name on the left. */
export const SoundPart = ({ speedPercent, onSpeedChange, voiceGroups, voiceId, voicesAvailable, voicesFailed, onRetryVoices, onVoiceChange, noVoiceNotice, voiceModelName, sleep, isPlaying }: SoundPartProps) => (
  <div className={styles.settings}>
    <SettingLine name="Speed"><SpeedPicker percent={speedPercent} onChange={onSpeedChange} /></SettingLine>
    {noVoiceNotice ?? <VoicePicker groups={voiceGroups} value={voiceId} available={voicesAvailable} modelName={voiceModelName} onChange={onVoiceChange} />}
    {voicesFailed && !noVoiceNotice && (
      <div className={styles.failed}>
        <span className={styles.error}>Couldn't load the voices.</span>
        <button type="button" className={controls.button} onClick={onRetryVoices}>Try again</button>
      </div>
    )}
    <SettingLine name="Sleep"><SleepPicker timer={sleep} isPlaying={isPlaying} /></SettingLine>
    <SettingLine name="Text"><TextSizePicker /></SettingLine>
  </div>
);
