import { useEffect } from 'react';
import { finishWriting, useHasUnsavedNotes } from '../../hooks/leftNotes';
import type { DesktopCommands } from '../commands/types';
import { keysArrived } from '../utils/keysArrived';

/** The app ends before the page is told, so the shell asks first while a note is open or waits to be saved: it is saved, or the window stays. */
export const useWindowClosing = (commands: DesktopCommands): void => {
  const hasUnsavedNotes = useHasUnsavedNotes();
  useEffect(() => {
    commands.noteOpen(hasUnsavedNotes).catch((cause: unknown) => console.error('Telling of an open note failed', cause));
  }, [commands, hasUnsavedNotes]);

  useEffect(() => commands.onWindowClosing(() => {
    keysArrived().then(finishWriting).then((mayClose) => commands.windowCloseAnswer(mayClose)).catch((cause: unknown) => console.error('Answering the closing window failed', cause));
  }), [commands]);
};
