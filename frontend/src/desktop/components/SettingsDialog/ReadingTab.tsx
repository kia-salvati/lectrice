import { useId } from 'react';
import { TextSizePicker } from '../../../components/TextSizePicker/TextSizePicker';
import { stayAwakeSetting, stepBackSetting, themeSetting } from '../../../hooks/settings';
import { useStoredSetting } from '../../../hooks/storedSetting';
import { THEMES } from '../../../utils/theme';
import type { Theme } from '../../../utils/theme';
import desktop from '../../styles/controls.module.css';
import { Switch } from '../../../components/Switch/Switch';
import styles from './ReadingTab.module.css';

const THEME_LABEL: Record<Theme, string> = { system: 'System', light: 'Light', dark: 'Dark' };
const PREVIEW = 'The quick reader turns the page.';

const ThemeChoice = ({ labelledBy }: { labelledBy: string }) => {
  const [theme, setTheme] = useStoredSetting(themeSetting);
  return (
    <div className={styles.choices} role="radiogroup" aria-labelledby={labelledBy}>
      {THEMES.map((candidate) => (
        <label key={candidate} className={styles.choice}>
          <input type="radio" name="theme" value={candidate} checked={candidate === theme} onChange={() => setTheme(candidate)} />
          <span>{THEME_LABEL[candidate]}</span>
        </label>
      ))}
    </div>
  );
};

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

/** F3-A, F6-A: how the text looks, and how Play comes back after a pause. Every change shows at once, in the book behind the dialog, too. */
export const ReadingTab = () => {
  const themeId = useId();
  return (
    <div>
      <div className={styles.row}>
        <div>
          <div className={styles.name}>Text size</div>
          <div className={desktop.meta}>Ctrl + and Ctrl − change it while you read</div>
        </div>
        <TextSizePicker />
      </div>
      <div className={styles.row}>
        <div id={themeId} className={styles.name}>Theme</div>
        <ThemeChoice labelledBy={themeId} />
      </div>
      <SwitchRow setting={stepBackSetting} name="Step back after a long pause" note="After 5 minutes, Play starts a sentence earlier" />
      <SwitchRow setting={stayAwakeSetting} name="Keep the computer awake while listening" note="Only while it is plugged in." />
      <p className={styles.preview}>{PREVIEW}</p>
    </div>
  );
};
