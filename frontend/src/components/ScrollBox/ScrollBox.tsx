import { useEffect, useRef, useState } from 'react';
import { ChevronIcon } from '../icons/icons';
import styles from './ScrollBox.module.css';

interface ScrollBoxProps extends React.ComponentPropsWithoutRef<'div'> {
  /** Laid out inside the part that scrolls. */
  children: React.ReactNode;
}

/** Heights are rounded, so a box at its end can be a little short of it. */
const END_TOLERANCE_PX = 2;

/** Scrolls when its content doesn't fit, and says so: no scrollbar is drawn anywhere, so the last line fades under an arrow while more follows. */
export const ScrollBox = ({ className = '', children, ...rest }: ScrollBoxProps) => {
  const boxRef = useRef<HTMLDivElement>(null);
  const [hasMore, setHasMore] = useState(false);

  useEffect(() => {
    const box = boxRef.current;
    if (!box) return;
    const look = () => setHasMore(box.scrollHeight - box.scrollTop - box.clientHeight > END_TOLERANCE_PX);
    const sizes = new ResizeObserver(look);
    sizes.observe(box);
    // What is inside can grow without the box changing its size.
    const contents = new MutationObserver(look);
    contents.observe(box, { childList: true, subtree: true, characterData: true });
    box.addEventListener('scroll', look, { passive: true });
    return () => {
      sizes.disconnect();
      contents.disconnect();
      box.removeEventListener('scroll', look);
    };
  }, []);

  return (
    <div className={styles.frame}>
      <div ref={boxRef} className={`${styles.box} ${className}`} {...rest}>{children}</div>
      {hasMore && <span className={styles.more} aria-hidden="true"><ChevronIcon /></span>}
    </div>
  );
};
