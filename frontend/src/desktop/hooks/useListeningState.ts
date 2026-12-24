import { useEffect } from 'react';
import { stayAwakeSetting } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import type { DesktopCommands } from '../commands/types';

/** The shell takes a page that is silent for 90 s for dead and lets the computer sleep; this is often enough also with slowed timers. */
const REPEAT_MS = 20_000;

/** Tells the shell that a book is being listened to, and whether the reader wants the computer to stay awake for it. The rest (plug, hold, release) is the shell's. */
export const useListeningState = (commands: DesktopCommands, playing: boolean): void => {
  const [setting] = useStoredSetting(stayAwakeSetting);
  const stayAwake = setting === 'on';
  useEffect(() => {
    const tell = () => {
      commands.listeningState({ playing, stayAwake }).catch((cause: unknown) => console.error('Listening state failed', cause));
    };
    tell();
    if (!playing) return;
    const repeat = setInterval(tell, REPEAT_MS);
    return () => clearInterval(repeat);
  }, [commands, playing, stayAwake]);
};
