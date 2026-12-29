import { useEffect, useRef } from 'react';
import { themeSetting } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import { whenVoiceHasRoom } from '../../player/voiceRoom';
import type { Theme } from '../../utils/theme';
import type { DesktopCommands } from '../commands/types';

/** The page shows its new colours first. */
const AFTER_THE_PAGE_MS = 100;

/**
 * Tells the shell which theme is picked, at the start and on every change: the window's background and title bar follow, also at the next start.
 * While somebody listens to a long book this can take until a long sentence or a pause.
 */
export const useWindowTheme = (commands: DesktopCommands): void => {
  const [theme] = useStoredSetting(themeSetting);
  const toldRef = useRef<Theme | null>(null);

  useEffect(() => {
    if (toldRef.current === theme) return;
    const tell = () => {
      toldRef.current = theme;
      commands.windowTheme(theme).catch((cause: unknown) => console.error('Window theme failed', cause));
    };
    if (toldRef.current === null) {
      tell();
      return;
    }
    let callOff = () => {};
    const timer = setTimeout(() => { callOff = whenVoiceHasRoom(tell); }, AFTER_THE_PAGE_MS);
    return () => {
      clearTimeout(timer);
      callOff();
    };
  }, [commands, theme]);
};
