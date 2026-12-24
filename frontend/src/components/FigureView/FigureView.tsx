import { useCallback, useRef, useState } from 'react';
import type { DocumentId, FigureImage } from '../../types/document';
import { enlargeLabel, figureAltText, figureBox, missingImageNote } from '../../utils/figures';
import { FigureViewer } from './FigureViewer';
import styles from './FigureView.module.css';
import { useFigureImage } from './useFigureImage';

interface FigureViewProps {
  documentId: DocumentId;
  /** Missing when the server could not render the figure. */
  image: FigureImage | undefined;
  /** The caption that follows the figure, or null. */
  caption: string | null;
  /** The figure's page in the PDF, and its printed label. */
  pageIndex: number;
  pageLabel: string;
  /** The PageMarker to place first, or null. */
  marker: React.ReactNode;
}

interface FigurePictureProps { documentId: DocumentId; image: FigureImage; caption: string | null; pageIndex: number; pageLabel: string; }

type Decoding = 'pending' | 'shown' | 'broken';

const IMAGE_CLASS: Record<Decoding, string> = { pending: styles.image, shown: `${styles.image} ${styles.imageShown}`, broken: styles.image };

/** The article hears the button by `data-page-index`, as the page numbers. */
const MissingNote = ({ pageIndex, pageLabel }: { pageIndex: number; pageLabel: string }) => (
  <p className={styles.missing}>{missingImageNote(pageLabel)} <button type="button" className={styles.seePage} data-page-index={pageIndex}>See page</button></p>
);

const FigurePicture = ({ documentId, image, caption, pageIndex, pageLabel }: FigurePictureProps) => {
  const spaceRef = useRef<HTMLDivElement>(null);
  const enlargeRef = useRef<HTMLButtonElement>(null);
  const picture = useFigureImage(documentId, image.id, spaceRef);
  const [decoding, setDecoding] = useState<Decoding>('pending');
  const [isViewerOpen, setIsViewerOpen] = useState(false);

  const closeViewer = useCallback(() => {
    setIsViewerOpen(false);
    enlargeRef.current?.focus();
  }, []);

  if (picture.status === 'failed' || decoding === 'broken') return <MissingNote pageIndex={pageIndex} pageLabel={pageLabel} />;

  const box = figureBox(image);
  const altText = figureAltText(caption, pageLabel);
  return (
    <div ref={spaceRef} className={styles.space} style={{ width: `${box.widthPercent}%`, aspectRatio: box.aspectRatio }}>
      {picture.status === 'ready' && (
        <button ref={enlargeRef} type="button" className={styles.enlarge} aria-label={enlargeLabel(pageLabel)} onClick={() => setIsViewerOpen(true)}>
          <img className={IMAGE_CLASS[decoding]} src={picture.url} alt={altText} width={image.width} height={image.height} onLoad={() => setDecoding('shown')} onError={() => setDecoding('broken')} />
        </button>
      )}
      {picture.status === 'ready' && isViewerOpen && <FigureViewer url={picture.url} altText={altText} caption={caption} onClose={closeViewer} />}
    </div>
  );
};

/** A picture from the PDF at its place in the text. Never highlighted and never a jump target: playback has nothing to read here. */
export const FigureView = ({ documentId, image, caption, pageIndex, pageLabel, marker }: FigureViewProps) => (
  <figure className={styles.figure}>
    {marker}
    {image ? <FigurePicture documentId={documentId} image={image} caption={caption} pageIndex={pageIndex} pageLabel={pageLabel} /> : <MissingNote pageIndex={pageIndex} pageLabel={pageLabel} />}
  </figure>
);
