import { useEffect, useRef } from 'react';
import type { DesktopCommands, OpenedFiles } from '../commands/types';

/**
 * PDFs opened with Lectrice from outside, at the start and later. The shell hands every file out once, so what it
 * answered goes on to `onOpened` whatever happens to the component meanwhile.
 */
export const useOpenedFiles = (commands: DesktopCommands, onOpened: (opened: OpenedFiles) => void): void => {
  const onOpenedRef = useRef(onOpened);
  useEffect(() => {
    onOpenedRef.current = onOpened;
  });

  useEffect(() => {
    const take = () => {
      commands.takeOpenedFiles().then((opened) => {
        if (opened.files.length > 0 || opened.leftOut > 0) onOpenedRef.current(opened);
      }).catch((cause: unknown) => console.error('Opened files could not be taken', cause));
    };
    const stop = commands.onOpenedFiles(take);
    take();
    return stop;
  }, [commands]);
};
