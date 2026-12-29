import { useEffect, useRef } from 'react';
import controls from '../../styles/controls.module.css';
import { formatVoiceOption } from '../../utils/voices';
import type { Voice } from '../../types/voice';
import { ChevronIcon } from '../icons/icons';
import styles from './VoicePicker.module.css';

interface VoicePickerProps {
  /** The one that reads; null while the voices aren't known. */
  voice: Voice | null;
  /** The line about the voice model. */
  describedBy?: string;
  /** The list was open just now: the focus comes back to where it had been. */
  takesFocus: boolean;
  onOpen: () => void;
}

/** The voice that reads, and the way to the list of all. */
export const VoicePicker = ({ voice, describedBy, takesFocus, onOpen }: VoicePickerProps) => {
  const buttonRef = useRef<HTMLButtonElement>(null);
  const takesFocusRef = useRef(takesFocus);
  useEffect(() => {
    if (takesFocusRef.current) buttonRef.current?.focus();
  }, []);
  const name = voice === null ? '' : formatVoiceOption(voice);
  return (
    <button ref={buttonRef} type="button" className={`${controls.select} ${styles.voice}`} disabled={voice === null} aria-label={`Voice: ${name}`} aria-describedby={describedBy} onClick={onOpen}>
      <span className={styles.name}>{name}</span><ChevronIcon />
    </button>
  );
};
