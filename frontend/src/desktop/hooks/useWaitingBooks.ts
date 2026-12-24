import { useEffect, useState } from 'react';
import type { DesktopCommands } from '../commands/types';

/** How many books of restored backups wait for their PDF. Another `version` asks again: a backup was restored or a book came in. */
export const useWaitingBooks = (commands: DesktopCommands, version: number): number => {
  const [count, setCount] = useState(0);
  useEffect(() => {
    let isCurrent = true;
    // Only a hint: everything works without it.
    commands.backupWaiting().then((waiting) => {
      if (isCurrent) setCount(waiting);
    }).catch((cause: unknown) => console.warn('Asking for the waiting books failed', cause));
    return () => { isCurrent = false; };
  }, [commands, version]);
  return count;
};
