import { useId } from 'react';
import { SHORTCUTS } from '../../config/shortcuts';
import { letterKeysSetting } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import { Switch } from '../Switch/Switch';
import styles from './KeysPanel.module.css';

/** F12-A: every key, and the switch for those of one letter or sign. */
export const KeysPanel = ({ isDesktop }: { isDesktop: boolean }) => {
  const [letterKeys, setLetterKeys] = useStoredSetting(letterKeysSetting);
  const switchId = useId();
  const noteId = useId();
  const shown = SHORTCUTS.filter((shortcut) => isDesktop || !shortcut.isDesktopOnly);
  return (
    <div>
      <dl className={styles.keys}>
        {shown.map(({ modifier, keys, does }) => (
          <div key={does} className={styles.row}>
            <dt className={styles.names}>
              {modifier && <kbd>{modifier}</kbd>}
              {keys.map(({ key, label }) => label && <kbd key={key}>{label}</kbd>)}
            </dt>
            <dd>{does}</dd>
          </div>
        ))}
      </dl>
      <div className={styles.choice}>
        <div>
          <label htmlFor={switchId} className={styles.name}>Keys with one letter or sign</label>
          <div id={noteId} className={styles.note}>B, C, F, S and ?. Switch off if you control the computer by voice.</div>
        </div>
        <Switch id={switchId} checked={letterKeys === 'on'} describedBy={noteId} onChange={(on) => setLetterKeys(on ? 'on' : 'off')} />
      </div>
    </div>
  );
};
