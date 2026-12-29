import { useState } from 'react';
import { MESSAGE_MS } from '../../config/constants';
import type { AddedNews } from '../../hooks/useImportQueue';
import { useGoesAfter } from '../../hooks/useGoesAfter';

/** Its time runs only where it is seen. Answers with how to say that it is pointed at. */
export const useAddedTime = ({ id }: AddedNews, onDismiss: (id: number) => void): ((held: boolean) => void) => {
  const [isHeld, setHeld] = useState(false);
  useGoesAfter(id, MESSAGE_MS, isHeld, () => onDismiss(id));
  return setHeld;
};
