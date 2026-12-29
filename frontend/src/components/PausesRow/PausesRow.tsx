import { useId } from 'react';
import { pausesSetting } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import { useLasts } from '../../hooks/useLasts';
import { PREPARING_SHOWN_AFTER_MS } from '../../hooks/useShownStatus';
import { useVoiceSample } from '../../player/useVoiceSample';
import controls from '../../styles/controls.module.css';
import { PAUSE_STYLES, PAUSE_STYLE_LABEL } from '../../utils/pauses';
import { PREPARING_AUDIO } from '../../utils/playerStatus';
import type { PauseStyle } from '../../utils/timeLeft';
import { useAnnounced } from '../Announcer/useAnnounce';
import { PauseIcon, SpeakerIcon, WaitIcon } from '../icons/icons';
import { PillChoice } from '../PillChoice/PillChoice';
import styles from './PausesRow.module.css';

const PreparingNote = () => {
  useAnnounced(PREPARING_AUDIO);
  return <div className={styles.note}>{PREPARING_AUDIO}</div>;
};

/** The setting for the pauses, and a sample with them. `voiceId`: the voice that reads; null while nothing can be heard. */
export const PausesRow = ({ voiceId }: { voiceId: string | null }) => {
  const [pauses, setPauses] = useStoredSetting(pausesSetting);
  const { heard, failedVoiceId, toggle, hear } = useVoiceSample();
  const nameId = useId();
  const noteId = useId();
  const isPreparing = heard !== null && !heard.isPlaying;
  // All its sentences are made before the first one is heard, which takes some seconds the first time.
  const isLongWait = useLasts(isPreparing, PREPARING_SHOWN_AFTER_MS);

  const choose = (next: PauseStyle) => {
    setPauses(next);
    // Whoever listens wants to hear the difference.
    if (heard !== null) hear(heard.voiceId, next);
  };
  return (
    <div className={styles.row}>
      <div className={styles.line}>
        <div>
          <div id={nameId} className={styles.name}>Pauses</div>
          <div className={styles.notes}>
            <div id={noteId} className={isLongWait ? `${styles.note} ${styles.away}` : styles.note}>Between sentences, paragraphs and titles</div>
            {isLongWait && <PreparingNote />}
          </div>
        </div>
        <div className={styles.controls}>
          <PillChoice values={PAUSE_STYLES} labels={PAUSE_STYLE_LABEL} value={pauses} labelledBy={nameId} describedBy={noteId} onChange={choose} />
          <button
            type="button"
            className={`${controls.button} ${styles.hear}${heard === null ? '' : ` ${styles.heard}`}`}
            aria-describedby={nameId}
            aria-busy={isPreparing}
            aria-disabled={voiceId === null}
            onClick={(event) => {
              // The second click of a double-click.
              if (voiceId !== null && event.detail <= 1) toggle(voiceId, pauses);
            }}
          >
            {heard === null ? <SpeakerIcon /> : isPreparing ? <WaitIcon size={18} /> : <PauseIcon size={18} />}
            {heard === null ? 'Hear it' : 'Stop'}
          </button>
        </div>
      </div>
      {failedVoiceId !== null && <p className={styles.failed} role="alert">Couldn't play the sample. Try again.</p>}
    </div>
  );
};
