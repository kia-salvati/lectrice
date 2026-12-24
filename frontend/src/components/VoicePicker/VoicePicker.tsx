import { useId } from 'react';
import controls from '../../styles/controls.module.css';
import { formatVoiceOption } from '../../utils/voices';
import type { VoiceGroup } from '../../utils/voices';
import styles from './VoicePicker.module.css';

interface VoicePickerProps {
  groups: VoiceGroup[];
  value: string;
  available: boolean;
  /** The voice model in use, as a quiet line under the menu; null where it isn't known. */
  modelName: string | null;
  onChange: (voiceId: string) => void;
}

export const VoicePicker = ({ groups, value, available, modelName, onChange }: VoicePickerProps) => {
  const modelId = useId();
  return (
    <>
      <label>
        <span>Voice</span>
        <select className={controls.select} value={value} disabled={!available} aria-describedby={modelName === null ? undefined : modelId} onChange={(event) => onChange(event.target.value)}>
          {groups.map((group) => (
            <optgroup key={group.label} label={group.label}>
              {group.voices.map((voice) => <option key={voice.id} value={voice.id}>{formatVoiceOption(voice)}</option>)}
            </optgroup>
          ))}
        </select>
      </label>
      {modelName !== null && <p id={modelId} className={styles.model}>Voice model: {modelName}</p>}
    </>
  );
};
