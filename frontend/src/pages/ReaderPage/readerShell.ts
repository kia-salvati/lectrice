import type { ReadAloud } from '../../types/document';
import type { AudioExportState } from '../../hooks/useAudioExport';

/** What a shell's export panel gets from the reader. */
export interface ExportPanelContext {
  exportState: AudioExportState;
  /** The next export's voice and what it reads besides the text. */
  voiceName: string;
  readAloud: ReadAloud;
  /** The finished (or latest) job's voice. */
  fileVoiceName: string;
  /** The speech engine is ready. */
  canStart: boolean;
  /** Start, continue or export again, with the reader's voice and settings. */
  onStart: () => void;
  /** About how long the whole book is at 1×, from its length in characters. */
  bookSeconds: number;
}

/** What a shell (the desktop app) puts into the reader in place of the web app's parts. */
export interface ReaderShell {
  renderExportPanel: (context: ExportPanelContext) => React.ReactNode;
  /** In the popover instead of the Voice menu, while no voice is installed. */
  noVoiceNotice: React.ReactNode | null;
  /** The voice model in use, under the Voice menu; null when none is. The web app doesn't know its model. */
  voiceModelName: string | null;
  /** The gear in the strip at the top. */
  openSettings: () => void;
  /** The popover's last line; null while there is nothing to say. */
  panelNotice: React.ReactNode | null;
  /** The pill's status instead of "Speech engine unavailable" while there is no voice; the engine banner stays hidden then. */
  voiceStatus: string | null;
  /** Another number: a backup was restored, so the open book may have another name and more bookmarks. Its place is the reader's. */
  booksVersion: number;
  /** The reader wants to hear the book, also while its audio is prepared. False again when the reader closes. */
  onListeningChange: (isListening: boolean) => void;
  /** Open the popover with the export section in view (the export toast's "Open book"), then call `onOpenedAtExport`. */
  openAtExport: boolean;
  onOpenedAtExport: () => void;
}
