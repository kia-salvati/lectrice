import type { AddedNews } from '../../hooks/useImportQueue';
import controls from '../../styles/controls.module.css';
import type { DocumentId } from '../../types/document';
import { addedNewsParts } from '../../utils/importQueueText';
import type { ToastPlacement } from '../../utils/toastPlacement';
import { CheckIcon, CloseIcon } from '../icons/icons';
import toast from '../ToastCard/ToastCard.module.css';
import { ToastCard } from '../ToastCard/ToastCard';
import styles from './AddedNews.module.css';
import { useAddedTime } from './useAddedTime';

interface AddedCardProps {
  news: AddedNews;
  placement: ToastPlacement;
  onOpen: (documentId: DocumentId) => void;
  onDismiss: (id: number) => void;
}

/** "garden.pdf was added · Open", in the corner for some seconds. Screen readers have heard it already. */
export const AddedCard = ({ news, placement, onOpen, onDismiss }: AddedCardProps) => {
  const setHeld = useAddedTime(news, onDismiss);
  const { documentId } = news;
  const { name, words } = addedNewsParts(news);
  return (
    <ToastCard placement={placement} onHeldChange={setHeld}>
      <div className={toast.head}>
        <span className={toast.title}><span className={styles.icon}><CheckIcon /></span><span>{name !== null && <><bdi>{name}</bdi> </>}{words}</span></span>
        <button type="button" className={`${controls.iconButton} ${toast.dismiss}`} aria-label="Dismiss" onClick={() => onDismiss(news.id)}><CloseIcon /></button>
      </div>
      {documentId !== null && <div><button type="button" className={controls.button} onClick={() => onOpen(documentId)}>Open</button></div>}
    </ToastCard>
  );
};
