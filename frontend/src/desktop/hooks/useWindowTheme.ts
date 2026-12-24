import { useEffect } from 'react';
import { themeSetting } from '../../hooks/settings';
import { useStoredSetting } from '../../hooks/storedSetting';
import type { DesktopCommands } from '../commands/types';

/** Tells the shell which theme is picked, at the start and on every change: the window's background and title bar follow, also at the next start. */
export const useWindowTheme = (commands: DesktopCommands): void => {
  const [theme] = useStoredSetting(themeSetting);
  useEffect(() => {
    commands.windowTheme(theme).catch((cause: unknown) => console.error('Window theme failed', cause));
  }, [commands, theme]);
};
