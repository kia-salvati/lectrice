import { useState } from 'react';
import { ImportCard } from '../components/ImportCard/ImportCard';
import type { Imports } from '../hooks/useImportQueue';
import type { DocumentId } from '../types/document';
import type { ModelBundleId } from './commands/types';
import { BookRemovedToast } from './components/BookRemoval/BookRemovedToast';
import { CommandErrorToast } from './components/CommandErrorToast/CommandErrorToast';
import { PhoneVersionToast } from './components/PhoneVersionToast/PhoneVersionToast';
import { PhoneVoiceCard } from './components/PhoneVoiceCard/PhoneVoiceCard';
import { DesktopExportToast } from './DesktopExportToast';
import type { BookRemoval } from './hooks/useBookRemoval';
import type { CommandErrors } from './hooks/useCommandErrors';
import type { ExportSaves } from './hooks/useExportSaves';
import type { ExportToasts } from './hooks/useExportToasts';
import type { PhoneHelper } from './hooks/usePhoneHelper';
import { isToldInPanel } from './utils/exportToasts';
import type { ToastPlacement } from '../utils/toastPlacement';

interface DesktopCornerCardProps {
  commandErrors: CommandErrors;
  removal: BookRemoval;
  toasts: ExportToasts;
  saves: ExportSaves;
  imports: Imports;
  phone: PhoneHelper;
  /** Where the toasts go, given what the reader has open. */
  placement: ToastPlacement;
  /** The book whose ⋯ panel is open: how its export went is told there, so its toast waits. */
  bookInPanel: DocumentId | null;
  onShowLibrary: () => void;
  /** "Open book" on an export's toast: the reader, with the export section in view. */
  onOpenBook: (documentId: DocumentId) => void;
  onDownloadVoice: (bundleId: ModelBundleId) => void;
}

/** One card at a time in the corner: a refused command first, then the removed books' Undo (it runs out), PDFs that could not be added, the export toast, the PDFs being added, the version toast and the phone's voice. */
export const DesktopCornerCard = ({ commandErrors, removal, toasts, saves, imports, phone, placement, bookInPanel, onShowLibrary, onOpenBook, onDownloadVoice }: DesktopCornerCardProps) => {
  /** The voice whose download was started from the phone's card: the card stays closed for it. */
  const [phoneVoiceStarted, setPhoneVoiceStarted] = useState<ModelBundleId | null>(null);

  const errorToast = commandErrors.current;
  if (errorToast) return <CommandErrorToast key={errorToast.id} failure={errorToast} placement={placement} onDismiss={() => commandErrors.dismiss(errorToast.id)} />;

  if (removal.removed.length > 0) return <BookRemovedToast titles={removal.removed.map((book) => book.title)} placement={placement} onUndo={removal.undo} onDismiss={removal.settle} />;

  const importCard = imports.card && <ImportCard state={imports.card} placement={placement} onShow={onShowLibrary} onDismiss={imports.dismissCard} />;
  if (imports.card?.phase === 'ended') return importCard;

  const toastJob = toasts.current;
  if (toastJob && !isToldInPanel(toastJob, bookInPanel, saves.saveStateOf(toastJob.id))) {
    return (
      <DesktopExportToast
        key={toastJob.id}
        job={toastJob}
        saves={saves}
        placement={placement}
        onDismiss={() => toasts.dismiss(toastJob.id)}
        onOpenBook={() => {
          toasts.dismiss(toastJob.id);
          onOpenBook(toastJob.documentId);
        }}
      />
    );
  }

  if (importCard) return importCard;

  const versionMismatch = phone.status?.versionMismatch ?? null;
  if (versionMismatch) return <PhoneVersionToast mismatch={versionMismatch} placement={placement} onDismiss={phone.actions.dismissVersionMismatch} />;

  const phoneVoiceRequest = phone.status?.modelRequest ?? null;
  if (phoneVoiceRequest === null || phoneVoiceRequest.bundleId === phoneVoiceStarted) return null;
  return (
    <PhoneVoiceCard
      request={phoneVoiceRequest}
      placement={placement === 'corner' ? 'abovePill' : placement}
      onDownload={() => {
        onDownloadVoice(phoneVoiceRequest.bundleId);
        setPhoneVoiceStarted(phoneVoiceRequest.bundleId);
      }}
      onNotNow={phone.actions.dismissModelRequest}
    />
  );
};
