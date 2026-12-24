import type { ImportCardState } from '../../hooks/useImportQueue';
import controls from '../../styles/controls.module.css';
import { addingText, failedText, leftOutText, progressText } from '../../utils/importQueueText';
import type { ToastPlacement } from '../../utils/toastPlacement';
import { MAX_FILES_AT_ONCE } from '../../config/constants';
import { useAnnounced } from '../Announcer/useAnnounce';
import { CloseIcon } from '../icons/icons';
import toast from '../ToastCard/ToastCard.module.css';
import { ToastCard } from '../ToastCard/ToastCard';

interface ImportCardProps {
  state: ImportCardState;
  placement: ToastPlacement;
  /** Goes to the library, which shows the whole of it. */
  onShow: () => void;
  onDismiss: () => void;
}

const cardText = (state: ImportCardState): { title: string; detail: string | null } => {
  if (state.phase === 'importing') return { title: addingText(state.total), detail: state.total === 1 ? null : progressText(state.number, state.total) };
  const { failures, total, leftOut } = state;
  const leftOutLine = leftOut > 0 ? leftOutText(leftOut, MAX_FILES_AT_ONCE) : null;
  return failures.length > 0 ? { title: failedText(failures.length, total), detail: leftOutLine } : { title: leftOutLine ?? '', detail: null };
};

/** The import queue while a book is open: it goes on, and the library is one press away. */
export const ImportCard = ({ state, placement, onShow, onDismiss }: ImportCardProps) => {
  const { title, detail } = cardText(state);
  useAnnounced(title);
  return (
    <ToastCard placement={placement}>
      <div className={toast.head}>
        <span className={state.phase === 'ended' ? `${toast.title} ${toast.error}` : toast.title}>{title}</span>
        <button type="button" className={`${controls.iconButton} ${toast.dismiss}`} aria-label="Dismiss" onClick={onDismiss}><CloseIcon /></button>
      </div>
      {detail !== null && <p>{detail}</p>}
      <div><button type="button" className={controls.button} onClick={onShow}>Show</button></div>
    </ToastCard>
  );
};
