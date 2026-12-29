import { useId } from 'react';
import type { SleepTimer } from '../../hooks/useSleepTimer';
import controls from '../../styles/controls.module.css';
import type { Voice } from '../../types/voice';
import { SleepPicker } from '../SleepPicker/SleepPicker';
import { SpeedPicker } from '../SpeedPicker/SpeedPicker';
import { TextSizePicker } from '../TextSizePicker/TextSizePicker';
import { VoicePicker } from '../VoicePicker/VoicePicker';
import { VolumeSlider } from '../VolumeSlider/VolumeSlider';
import styles from './SoundPart.module.css';

interface SoundPartProps {
  speedPercent: number;
  onSpeedChange: (percent: number) => void;
  /** The one that reads; null while the voices aren't known. */
  voice: Voice | null;
  /** The voice list didn't load: a line under the voice offers `onRetryVoices`. */
  voicesFailed: boolean;
  onRetryVoices: () => void;
  onOpenVoices: () => void;
  /** The list of voices was left just now. */
  isBackFromVoices: boolean;
  /** Shown in place of the voice while none is installed (desktop). */
  noVoiceNotice?: React.ReactNode;
  /** The voice model in use, where the shell knows it (desktop): a quiet line under the voice. */
  voiceModelName: string | null;
  sleep: SleepTimer;
  isPlaying: boolean;
}

/** The control names itself for a screen reader. */
const SettingLine = ({ name, children }: { name: string; children: React.ReactNode }) => <div className={styles.line}><span aria-hidden="true">{name}</span>{children}</div>;

/** How the reading sounds and looks: one line per setting, its name on the left. */
export const SoundPart = ({ speedPercent, onSpeedChange, voice, voicesFailed, onRetryVoices, onOpenVoices, isBackFromVoices, noVoiceNotice, voiceModelName, sleep, isPlaying }: SoundPartProps) => {
  const modelId = useId();
  const hasModelLine = !noVoiceNotice && voiceModelName !== null;
  return (
    <div className={styles.settings}>
      <SettingLine name="Speed"><SpeedPicker percent={speedPercent} onChange={onSpeedChange} /></SettingLine>
      {noVoiceNotice ?? <SettingLine name="Voice"><VoicePicker voice={voice} describedBy={hasModelLine ? modelId : undefined} takesFocus={isBackFromVoices} onOpen={onOpenVoices} /></SettingLine>}
      {hasModelLine && <p id={modelId} className={styles.model}>Voice model: {voiceModelName}</p>}
      {voicesFailed && !noVoiceNotice && (
        <div className={styles.failed}>
          <span className={styles.error}>Couldn't load the voices.</span>
          <button type="button" className={controls.button} onClick={onRetryVoices}>Try again</button>
        </div>
      )}
      <SettingLine name="Volume"><VolumeSlider /></SettingLine>
      <SettingLine name="Sleep"><SleepPicker timer={sleep} isPlaying={isPlaying} /></SettingLine>
      <SettingLine name="Text"><TextSizePicker /></SettingLine>
    </div>
  );
};
