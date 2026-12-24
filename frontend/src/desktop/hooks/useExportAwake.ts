import type { DesktopCommands, ExportAwake } from '../commands/types';
import { useShellStatus } from './useShellStatus';
import type { ShellStatusSource } from './useShellStatus';

const EXPORT_AWAKE: ShellStatusSource<ExportAwake> = {
  command: 'export_awake',
  read: (commands) => commands.exportAwake(),
  subscribe: (commands, listener) => commands.onExportAwake(listener),
};

/** Whether the computer is kept from falling asleep for an export. Null until the shell has answered. */
export const useExportAwake = (commands: DesktopCommands): ExportAwake | null => useShellStatus(commands, EXPORT_AWAKE).status;
