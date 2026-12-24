import { useEffect, useState } from 'react';
import { ReaderStrip } from '../../components/ReaderStrip/ReaderStrip';
import { useDocument } from '../../hooks/useDocument';
import { useSpeechEngine } from '../../hooks/useSpeechEngine';
import { useVoices } from '../../hooks/useVoices';
import centered from '../../styles/centered.module.css';
import controls from '../../styles/controls.module.css';
import type { DocumentId } from '../../types/document';
import type { OpenPanels } from '../../utils/toastPlacement';
import { openProblem } from './openProblem';
import { OpeningDocument } from './OpeningDocument';
import styles from './ReaderPage.module.css';
import type { ReaderShell } from './readerShell';
import { ReaderScreen } from './ReaderScreen';

interface ReaderPageProps { documentId: DocumentId; onBack: () => void; onOpenPanelsChange: (panels: OpenPanels) => void; shell?: ReaderShell; }

const APP_TITLE = 'Lectrice';

export const ReaderPage = ({ documentId, onBack, onOpenPanelsChange, shell }: ReaderPageProps) => {
  // Three independent requests, started together.
  const load = useDocument(documentId, shell?.booksVersion);
  const voices = useVoices();
  const engine = useSpeechEngine();
  const [stripSlot, setStripSlot] = useState<HTMLElement | null>(null);

  const title = load.document?.title;
  useEffect(() => {
    if (title) document.title = `${title} · ${APP_TITLE}`;
    return () => {
      document.title = APP_TITLE;
    };
  }, [title]);

  const content = () => {
    // Leaving the page aborts the load, which cancels an update.
    if (load.status === 'loading') return <OpeningDocument isUpdating={load.isUpdating} onCancel={onBack} />;

    if (load.status === 'failed' || load.document === null) {
      const problem = openProblem(load.error);
      return (
        <div className={centered.centered}>
          <div className={styles.problem} role="alert">
            <h1 className={centered.title}>{problem.title}</h1>
            <p className={centered.text}>{problem.text}</p>
          </div>
          <div className={centered.actions}>
            {problem.canRetry && <button type="button" className={`${controls.button} ${controls.primary}`} onClick={load.retry}>Try again</button>}
            <button type="button" className={controls.button} onClick={onBack}>Back to library</button>
          </div>
        </div>
      );
    }

    return <ReaderScreen document={load.document} voices={voices} engine={engine} stripSlot={stripSlot} onOpenPanelsChange={onOpenPanelsChange} shell={shell} />;
  };

  return (
    <>
      {/* The same one in every state of the page, so the focus stays on it when the book has opened. */}
      <ReaderStrip onLibrary={onBack} onOpenSettings={shell?.openSettings} chaptersRef={setStripSlot} />
      <div className={styles.underStrip}>{content()}</div>
    </>
  );
};
