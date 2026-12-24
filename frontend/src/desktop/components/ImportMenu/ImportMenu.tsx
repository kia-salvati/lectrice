import { ChevronIcon } from '../../../components/icons/icons';
import { Menu } from '../../../components/Menu/Menu';
import type { ModelImportKind } from '../../commands/types';
import desktop from '../../styles/controls.module.css';
import styles from './ImportMenu.module.css';

interface ImportMenuProps {
  /** "Import…" on the first-run screen, "Import a model…" in the settings. */
  label: string;
  /** A download or import is under way: the button is disabled. */
  disabled: boolean;
  /** Why it is disabled, as its tooltip; none while an import is checked, whose progress shows right above. */
  busyTitle: string | undefined;
  /** "Model file (.tar.bz2)…", from the archives the shell offers. */
  fileLabel: string;
  onImport: (kind: ModelImportKind) => void;
}

const FOLDER_LABEL = 'Unpacked model folder…';

/** S1-A: a menu button that offers the two ways to import a voice model. */
export const ImportMenu = ({ label, disabled, busyTitle, fileLabel, onImport }: ImportMenuProps) => (
  <Menu
    buttonClass={`${desktop.textButton} ${styles.button}`}
    disabled={disabled}
    title={disabled ? busyTitle : undefined}
    items={[{ label: fileLabel, onPick: () => onImport('archive') }, { label: FOLDER_LABEL, onPick: () => onImport('folder') }]}
  >
    {label}<span className={styles.chevron}><ChevronIcon /></span>
  </Menu>
);
