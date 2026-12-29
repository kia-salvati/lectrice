import { KeysPanel } from '../components/KeysPanel/KeysPanel';
import { LectriceWords } from '../components/LectriceWords/LectriceWords';
import type { AppInfo, Licenses, LinkId, ModelStatus } from './commands/types';
import { AboutTab } from './components/SettingsDialog/AboutTab';
import { BackupTab } from './components/SettingsDialog/BackupTab';
import { PhoneTabState } from './components/SettingsDialog/PhoneTabState';
import { ReadingTab } from './components/SettingsDialog/ReadingTab';
import { SettingsDialog } from './components/SettingsDialog/SettingsDialog';
import type { SettingsTab } from './components/SettingsDialog/SettingsDialog';
import { VoiceModelTab } from './components/SettingsDialog/VoiceModelTab';
import type { Backup } from './hooks/useBackup';
import type { ModelSetup } from './hooks/useModelSetup';
import type { PhoneHelper } from './hooks/usePhoneHelper';

interface DesktopSettingsProps {
  initialTab: SettingsTab;
  status: ModelStatus;
  /** The voice that reads; null while nothing can be heard. */
  voiceId: string | null;
  setup: ModelSetup;
  onTryVoiceAgain: () => void;
  phone: PhoneHelper;
  backup: Backup;
  /** Books of restored backups whose PDF isn't here yet. */
  waitingBooks: number;
  /** Null until the shell has answered; the tab stays empty until then. */
  info: AppInfo | null;
  licenses: Licenses | null;
  onOpenLink: (linkId: LinkId) => void;
  onClose: () => void;
  player: React.ReactNode;
}

/** The settings dialog with its tabs wired to the shell's state. */
export const DesktopSettings = ({ initialTab, status, voiceId, setup, onTryVoiceAgain, phone, backup, waitingBooks, info, licenses, onOpenLink, onClose, player }: DesktopSettingsProps) => {
  const activeBundle = status.bundles.find((bundle) => bundle.active) ?? null;
  return (
    <SettingsDialog
      initialTab={initialTab}
      onClose={onClose}
      player={player}
      readingTab={<ReadingTab voiceId={voiceId} />}
      wordsTab={<LectriceWords />}
      modelTab={(
        <VoiceModelTab
          status={status}
          exportingBookTitle={activeBundle?.usedByExports[0]?.title ?? null}
          refusedDelete={setup.refusedDelete}
          onDismissRefusedDelete={setup.dismissRefusedDelete}
          onDownload={setup.download}
          onPause={setup.pause}
          onCancel={setup.cancel}
          onActivate={(bundleId) => (activeBundle?.id === bundleId && status.engine === 'failed' ? onTryVoiceAgain() : void setup.activate(bundleId))}
          onDelete={setup.deleteBundle}
          onImport={setup.importModel}
          importKind={setup.importKind}
        />
      )}
      phoneTab={<PhoneTabState phone={phone} />}
      backupTab={<BackupTab backup={backup} waitingBooks={waitingBooks} />}
      keysTab={<KeysPanel isDesktop />}
      aboutTab={info && <AboutTab info={info} licenses={licenses} onOpenLink={onOpenLink} />}
    />
  );
};
