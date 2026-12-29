import { useId } from 'react';
import { PageLook } from '../../../components/PageLook/PageLook';
import { PausesRow } from '../../../components/PausesRow/PausesRow';
import { stayAwakeSetting, stepBackSetting } from '../../../hooks/settings';
import { useStoredSetting } from '../../../hooks/storedSetting';
import desktop from '../../styles/controls.module.css';
import { Switch } from '../../../components/Switch/Switch';
import styles from './ReadingTab.module.css';

const PREVIEW = 'The quick reader turns the page.';

const SwitchRow = ({ setting, name, note }: { setting: typeof stepBackSetting; name: string; note: string }) => {
  const [value, setValue] = useStoredSetting(setting);
  const switchId = useId();
  const noteId = useId();
  return (
    <div className={styles.row}>
      <div>
        <label htmlFor={switchId} className={styles.name}>{name}</label>
        <div id={noteId} className={desktop.meta}>{note}</div>
      </div>
      <Switch id={switchId} checked={value === 'on'} describedBy={noteId} onChange={(on) => setValue(on ? 'on' : 'off')} />
    </div>
  );
};

/** How the text looks, the pauses in the reading, and how Play comes back after a long one. `voiceId`: the voice that reads, for a sample. Every change shows at once, in the book behind the dialog, too. */
export const ReadingTab = ({ voiceId }: { voiceId: string | null }) => (
  <div>
    <div className={styles.look}>
      <PageLook sizeNote="Ctrl + and Ctrl − change it while you read" />
      <p className={styles.preview}>{PREVIEW}</p>
    </div>
    <PausesRow voiceId={voiceId} />
    <SwitchRow setting={stepBackSetting} name="Step back after a long pause" note="After 5 minutes, Play starts a sentence earlier" />
    <SwitchRow setting={stayAwakeSetting} name="Keep the computer awake while listening" note="Only while it is plugged in." />
  </div>
);
