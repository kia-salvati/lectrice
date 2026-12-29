import { useEffect, useId, useRef } from 'react';
import controls from '../../styles/controls.module.css';
import type { HeardSample, Voice } from '../../types/voice';
import { genderText } from '../../utils/voices';
import type { VoiceGroup } from '../../utils/voices';
import { PauseIcon, SpeakerIcon, WaitIcon } from '../icons/icons';
import styles from './VoiceList.module.css';

interface VoiceListProps {
  groups: readonly VoiceGroup[];
  /** The one that reads. */
  usedVoiceId: string;
  onUse: (voiceId: string) => void;
  /** The one that says its sample, which needn't be the one that reads. */
  heard: HeardSample | null;
  failedVoiceId: string | null;
  onToggleSample: (voiceId: string) => void;
}

const SampleButton = ({ voice, heard, onToggle }: { voice: Voice; heard: HeardSample | null; onToggle: () => void }) => {
  const isPreparing = heard !== null && !heard.isPlaying;
  return (
    <button
      type="button"
      className={`${controls.iconButton} ${styles.speaker}${heard === null ? '' : ` ${styles.heard}`}`}
      aria-label={`${heard === null ? 'Hear' : 'Stop'} ${voice.name}`}
      aria-busy={isPreparing}
      onClick={(event) => {
        // The second click of a double-click.
        if (event.detail <= 1) onToggle();
      }}
    >
      {heard === null ? <SpeakerIcon /> : isPreparing ? <WaitIcon size={18} /> : <PauseIcon size={18} />}
    </button>
  );
};

/** Every voice by its language: pick the one that reads, or only hear one. The focus is on the one that reads when the list opens. */
export const VoiceList = ({ groups, usedVoiceId, onUse, heard, failedVoiceId, onToggleSample }: VoiceListProps) => {
  const id = useId();
  const usedRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    usedRef.current?.scrollIntoView({ block: 'center' });
    usedRef.current?.focus({ preventScroll: true });
  }, []);

  return (
    <div role="radiogroup" aria-label="Voice">
      {groups.map(({ label, voices }) => (
        <div key={label} className={styles.group} role="group" aria-label={label}>
          <h3 className={styles.language}>{label}</h3>
          {voices.map((voice) => {
            const isUsed = voice.id === usedVoiceId;
            return (
              <div key={voice.id}>
                <div className={styles.row}>
                  <label className={styles.voice}>
                    <input ref={isUsed ? usedRef : undefined} type="radio" name={id} checked={isUsed} onChange={() => onUse(voice.id)} />
                    <span className={isUsed ? `${styles.name} ${styles.used}` : styles.name}>{voice.name}</span>
                    <span className={styles.gender}>{genderText(voice)}</span>
                  </label>
                  <SampleButton voice={voice} heard={heard?.voiceId === voice.id ? heard : null} onToggle={() => onToggleSample(voice.id)} />
                </div>
                {failedVoiceId === voice.id && <p className={styles.failed} role="alert">Couldn't play the sample. Try again.</p>}
              </div>
            );
          })}
        </div>
      ))}
    </div>
  );
};
