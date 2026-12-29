import type { AddedNews } from '../../hooks/useImportQueue';
import type { DocumentId } from '../../types/document';
import { addedNewsParts, addedNewsText } from '../../utils/importQueueText';
import { CheckIcon } from '../icons/icons';
import { PillAction, PillMessage } from '../PillMessage/PillMessage';
import styles from './AddedNews.module.css';
import { useAddedTime } from './useAddedTime';

interface AddedMessageProps {
  news: AddedNews;
  onOpen: (documentId: DocumentId) => void;
  onDismiss: (id: number) => void;
}

/** The same as the `AddedCard`, among the messages above the small player. */
export const AddedMessage = ({ news, onOpen, onDismiss }: AddedMessageProps) => {
  const setHeld = useAddedTime(news, onDismiss);
  const { documentId } = news;
  const text = addedNewsText(news);
  const { name, words } = addedNewsParts(news);
  return (
    <PillMessage icon={<CheckIcon size={16} />} label={text} actions={documentId !== null && <PillAction onPress={() => onOpen(documentId)}>Open</PillAction>} onHeldChange={setHeld}>
      <span className={styles.line} title={text}>{name !== null && <bdi className={styles.name}>{name}</bdi>}<span className={styles.words}>{words}</span></span>
    </PillMessage>
  );
};
