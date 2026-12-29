import { useState } from 'react';
import type { EngineStatus, VoiceTrouble } from '../commands/types';

interface NoVoiceDialogState {
  isOpen: boolean;
  /** The last one that was told: during a try there is none. */
  trouble: VoiceTrouble | null;
  close: () => void;
}

/** The one window about a voice that is gone: it opens when the voice is lost, and when another try has failed. It stays while a try is under way. */
export const useNoVoiceDialog = (engine: EngineStatus | null, trouble: VoiceTrouble | null, isTrying: boolean): NoVoiceDialogState => {
  const [isOpen, setIsOpen] = useState(false);
  const [last, setLast] = useState<{ engine: EngineStatus | null; isTrying: boolean }>({ engine: null, isTrying: false });
  const [lastTrouble, setLastTrouble] = useState(trouble);
  if (trouble !== null && trouble !== lastTrouble) setLastTrouble(trouble);
  if (last.engine !== engine || last.isTrying !== isTrying) {
    setLast({ engine, isTrying });
    // The shell's events of a quick failure can come together, so that nobody sees it loading: the end of the try tells.
    const hasFailed = engine === 'failed' && (last.engine !== 'failed' || (last.isTrying && !isTrying));
    if (hasFailed) setIsOpen(true);
    else if (engine === 'ready' || engine === 'missing') setIsOpen(false);
  }
  return { isOpen, trouble: trouble ?? lastTrouble, close: () => setIsOpen(false) };
};
