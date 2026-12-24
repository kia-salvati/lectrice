import { ViewerDialog } from '../ViewerDialog/ViewerDialog';
import styles from './FigureViewer.module.css';

interface FigureViewerProps {
  url: string;
  altText: string;
  caption: string | null;
  /** Called after the viewer has closed, so the parent can put focus back on the figure. */
  onClose: () => void;
}

/** The enlarged picture. */
export const FigureViewer = ({ url, altText, caption, onClose }: FigureViewerProps) => (
  <ViewerDialog label={altText} onClose={onClose} footer={caption !== null && <p className={styles.caption}>{caption}</p>}>
    <img className={styles.picture} src={url} alt={altText} />
  </ViewerDialog>
);
