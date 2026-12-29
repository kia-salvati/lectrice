import { useEffect, useRef, useState } from 'react';
import { PlayerRoom } from '../../components/PlayerRoom/PlayerRoom';
import { ReaderStrip } from '../../components/ReaderStrip/ReaderStrip';
import { useBookOnScreen } from '../../player/useBookOnScreen';
import type { Speech } from '../../player/useSpeech';
import centered from '../../styles/centered.module.css';
import controls from '../../styles/controls.module.css';
import type { DocumentId } from '../../types/document';
import type { OpenPanels } from '../../utils/toastPlacement';
import { openProblem } from './openProblem';
import { OpeningDocument } from './OpeningDocument';
import styles from './ReaderPage.module.css';
import type { ReaderShell } from './readerShell';
import { ReaderScreen } from './ReaderScreen';

interface ReaderPageProps { documentId: DocumentId; speech: Speech; onBack: () => void; onOpenPanelsChange: (panels: OpenPanels) => void; shell?: ReaderShell; }

const APP_TITLE = 'Lectrice';

/** A book is opened: what could not be reached before may be there by now. */
const useAskAgain = ({ engine, voices }: Speech): void => {
  const askRef = useRef(() => {
    if (engine.state === 'failed' || engine.state === 'unreachable') engine.recheck();
    if (voices.status === 'failed') voices.retry();
  });
  useEffect(() => askRef.current(), []);
};

export const ReaderPage = ({ documentId, speech, onBack, onOpenPanelsChange, shell }: ReaderPageProps) => {
  const { load, book } = useBookOnScreen(documentId);
  const [chaptersSlot, setChaptersSlot] = useState<HTMLElement | null>(null);
  const [lookSlot, setLookSlot] = useState<HTMLElement | null>(null);
  useAskAgain(speech);

  const title = book?.title;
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
        <PlayerRoom className={centered.centered}>
          <div className={styles.problem} role="alert">
            <h1 className={centered.title}>{problem.title}</h1>
            <p className={centered.text}>{problem.text}</p>
          </div>
          <div className={centered.actions}>
            {problem.canRetry && <button type="button" className={`${controls.button} ${controls.primary}`} onClick={load.retry}>Try again</button>}
            <button type="button" className={controls.button} onClick={onBack}>Back to library</button>
          </div>
        </PlayerRoom>
      );
    }

    return book !== null && <ReaderScreen document={book} speech={speech} chaptersSlot={chaptersSlot} lookSlot={lookSlot} onLibrary={onBack} onOpenPanelsChange={onOpenPanelsChange} shell={shell} />;
  };

  return (
    <>
      {/* The same one in every state of the page, so the focus stays on it when the book has opened. */}
      <ReaderStrip onLibrary={onBack} onOpenSettings={shell?.openSettings} chaptersRef={setChaptersSlot} lookRef={setLookSlot} />
      <div className={styles.underStrip}>{content()}</div>
    </>
  );
};
