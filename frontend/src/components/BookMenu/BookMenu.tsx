import controls from '../../styles/controls.module.css';
import { EditIcon, MoreIcon, TrashIcon } from '../icons/icons';
import { Menu } from '../Menu/Menu';
import type { MenuItem } from '../Menu/Menu';
import styles from './BookMenu.module.css';

interface BookMenuProps {
  title: string;
  onRename: () => void;
  /** Without it (the web page) a book can't be removed. */
  onRemove?: () => void;
}

/** F15-A: "⋯" at the end of a book's line. */
export const BookMenu = ({ title, onRename, onRemove }: BookMenuProps) => {
  const items: MenuItem[] = [{ label: 'Rename…', icon: <EditIcon />, onPick: onRename }];
  if (onRemove) items.push({ label: 'Remove from library…', icon: <TrashIcon />, danger: true, onPick: onRemove });
  return <Menu buttonClass={`${controls.iconButton} ${styles.button}`} buttonLabel={`More for “${title}”`} title="More" align="right" items={items}><MoreIcon /></Menu>;
};
