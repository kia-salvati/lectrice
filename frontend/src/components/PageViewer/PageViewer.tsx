import { useEffect, useRef, useState } from 'react';
import type { DocumentId } from '../../types/document';
import { formatCount } from '../../utils/numbers';
import { formatPdfPage } from '../../utils/pages';
import { useAnnounce } from '../Announcer/useAnnounce';
import { ChevronIcon, MinusIcon, PlusIcon } from '../icons/icons';
import { ViewerDialog } from '../ViewerDialog/ViewerDialog';
import { BUSY_TEXT, DRAWING_TEXT, canTryAgain, pageProblemText } from './pageViewerText';
import styles from './PageViewer.module.css';
import { usePagePicture } from './usePagePicture';
import { FIT, ZOOM_STEPS, zoomIn, zoomOut } from './zoom';

interface PageViewerProps {
  documentId: DocumentId;
  /** The PDF page to start with, from 1. */
  firstPage: number;
  pageCount: number;
  pageLabelOf: (pageIndex: number) => string;
  onClose: () => void;
}

/** Until a page has told its own shape: a page of a book. */
const USUAL_RATIO = 0.7;

const RoundButton = ({ label, isAtEnd, className, onPress, children }: { label: string; isAtEnd: boolean; className: string; onPress: () => void; children: React.ReactNode }) => (
  <button type="button" className={`${styles.round} ${className}`} aria-label={label} title={label} aria-disabled={isAtEnd} onClick={isAtEnd ? undefined : onPress}>{children}</button>
);

/** F7-A: a page as the PDF shows it. Leafing here moves nothing in the book, and playback goes on. */
export const PageViewer = ({ documentId, firstPage, pageCount, pageLabelOf, onClose }: PageViewerProps) => {
  const [page, setPage] = useState(firstPage);
  const [zoom, setZoom] = useState<number>(FIT);
  const announce = useAnnounce();
  const roomRef = useRef<HTMLDivElement>(null);
  const isZoomed = zoom > FIT;

  const whole = usePagePicture(documentId, page, 'fit');
  // The sharper picture is asked for only while the reader looks closer, and takes the place of the first one when it is there.
  const closer = usePagePicture(documentId, page, isZoomed && whole.picture.status === 'ready' ? 'zoom' : null);
  const picture = closer.picture.status === 'ready' ? closer.picture : whole.picture;

  const heading = `Page ${pageLabelOf(page)} · ${formatPdfPage(page)} of ${formatCount(pageCount)}`;
  const { status } = whole.picture;
  const isBusy = whole.picture.status === 'loading' && whole.picture.isBusy;
  useEffect(() => {
    if (status === 'ready') announce(heading);
    else if (isBusy) announce(BUSY_TEXT);
  }, [announce, heading, status, isBusy]);

  const goTo = (next: number) => {
    if (next < 1 || next > pageCount) return;
    setPage(next);
    roomRef.current?.scrollTo(0, 0);
  };

  const handleKeyDown = (event: React.KeyboardEvent) => {
    if (event.altKey || event.metaKey) return;
    // Enlarged, the arrows move the page in its room, as in every other view that is too small.
    const leafing: Partial<Record<string, () => void>> = {
      PageDown: () => goTo(page + 1),
      PageUp: () => goTo(page - 1),
      ...(isZoomed ? {} : { ArrowRight: () => goTo(page + 1), ArrowLeft: () => goTo(page - 1) }),
    };
    // With Ctrl, too: the size of what one looks at is changed that way everywhere.
    const sizing: Partial<Record<string, () => void>> = {
      '+': () => setZoom(zoomIn),
      '=': () => setZoom(zoomIn),
      '-': () => setZoom(zoomOut),
      0: () => setZoom(FIT),
    };
    const action = sizing[event.key] ?? (event.ctrlKey ? undefined : leafing[event.key]);
    if (action === undefined) return;
    event.preventDefault();
    action();
  };

  // A finger scrolls by itself; a mouse has no way sideways without scrollbars, so it drags the page.
  const handleDrag = (event: React.PointerEvent) => {
    if (event.pointerType === 'mouse' && event.buttons === 1) roomRef.current?.scrollBy(-event.movementX, -event.movementY);
  };

  const shape = { '--ratio': picture.status === 'ready' ? picture.ratio : USUAL_RATIO, '--zoom': ZOOM_STEPS[zoom] } as React.CSSProperties;

  return (
    <ViewerDialog label={`Page ${pageLabelOf(page)} of the PDF`} heading={heading} onClose={onClose} onKeyDown={handleKeyDown}>
      <div className={styles.frame} data-backdrop="">
        <RoundButton label="Previous page" isAtEnd={page === 1} className={styles.previous} onPress={() => goTo(page - 1)}><ChevronIcon /></RoundButton>
        {/* Focusable, so the arrow keys can scroll the enlarged page. */}
        <div ref={roomRef} className={styles.room} tabIndex={isZoomed ? 0 : -1} role="group" aria-label="The page" data-backdrop="">
          {picture.status === 'ready' && <img className={isZoomed ? `${styles.page} ${styles.large}` : styles.page} style={shape} draggable={false} onPointerMove={isZoomed ? handleDrag : undefined} src={picture.url} alt={`Page ${pageLabelOf(page)} as printed`} onDoubleClick={() => setZoom(isZoomed ? FIT : zoomIn(zoomIn(FIT)))} />}
          {picture.status === 'loading' && <div className={`${styles.page} ${styles.blank}`} style={shape}><p className={styles.waiting}>{picture.isBusy ? BUSY_TEXT : DRAWING_TEXT}</p></div>}
          {picture.status === 'failed' && (
            <div className={styles.problem} role="alert">
              <p>{pageProblemText(picture.error)}</p>
              {canTryAgain(picture.error) && <button type="button" className={styles.again} onClick={whole.retry}>Try again</button>}
            </div>
          )}
        </div>
        <RoundButton label="Next page" isAtEnd={page === pageCount} className={styles.next} onPress={() => goTo(page + 1)}><ChevronIcon /></RoundButton>
        <div className={styles.zoom} role="group" aria-label="Size">
          <RoundButton label="Smaller" isAtEnd={!isZoomed} className={styles.small} onPress={() => setZoom(zoomOut)}><MinusIcon /></RoundButton>
          <RoundButton label="Larger" isAtEnd={zoom === ZOOM_STEPS.length - 1} className={styles.small} onPress={() => setZoom(zoomIn)}><PlusIcon /></RoundButton>
        </div>
      </div>
    </ViewerDialog>
  );
};
