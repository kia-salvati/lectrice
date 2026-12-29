import { useCallback, useRef } from 'react';
import { useAfterFileDialog } from './useAfterFileDialog';

export interface PdfChooser {
  /** Opens the system's file window. Browsers allow it only right from a click or a key. */
  open: () => void;
  /** Has to be somewhere on the page. */
  input: React.ReactNode;
}

/** The way to pick PDFs from the disk. `onChosen` hears of them once the window has closed, and not at all when it was cancelled. */
export const usePdfChooser = (onChosen: (files: File[]) => void): PdfChooser => {
  const inputRef = useRef<HTMLInputElement>(null);
  const afterFileDialog = useAfterFileDialog();
  const open = useCallback(() => inputRef.current?.click(), []);
  const input = (
    <input
      ref={inputRef}
      type="file"
      accept="application/pdf,.pdf"
      multiple
      hidden
      onChange={(event) => {
        // A copy: the list empties with the reset below.
        const files = Array.from(event.target.files ?? []);
        if (files.length > 0) afterFileDialog(() => onChosen(files));
        // Reset so choosing the same files again still fires a change.
        event.target.value = '';
      }}
    />
  );
  return { open, input };
};
