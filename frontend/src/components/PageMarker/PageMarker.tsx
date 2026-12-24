import { formatPageMarker, formatPdfPage } from '../../utils/pages';
import styles from './PageMarker.module.css';

interface PageMarkerProps { label: string; pageIndex: number; }

/**
 * "p. 37" in the margin (inline chip on phones); a press shows that page of the PDF. The article hears it by
 * `data-page-index`. Not a Tab stop, or a book would have hundreds of them: the keyboard's way is "See page" in the panel.
 * Not selectable, so copied text stays clean; never a sentence, so never spoken.
 */
export const PageMarker = ({ label, pageIndex }: PageMarkerProps) => (
  <button type="button" tabIndex={-1} className={styles.marker} data-page-index={pageIndex} aria-label={`See page ${label}`} title={`See this page · ${formatPdfPage(pageIndex)}`}>{formatPageMarker(label)}</button>
);
