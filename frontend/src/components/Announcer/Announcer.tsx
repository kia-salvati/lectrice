import { useCallback, useContext, useLayoutEffect, useMemo, useRef } from 'react';
import styles from './Announcer.module.css';
import { AnnounceContext, RegionsContext } from './useAnnounce';
import type { Announce, Regions } from './useAnnounce';

/**
 * Two live regions. They are on the page before there is anything to say and empty, because a screen reader only reads a
 * region whose text changes after it has seen it: a toast that mounts already filled would stay silent.
 * Every modal has its own, since it makes all that is outside of it dead.
 */
export const LiveRegions = () => {
  const register = useContext(RegionsContext);
  const politeRef = useRef<HTMLDivElement>(null);
  const urgentRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (politeRef.current === null || urgentRef.current === null) return;
    return register({ polite: politeRef.current, urgent: urgentRef.current });
  }, [register]);

  return (
    <>
      <div ref={politeRef} className={styles.srOnly} role="status" aria-live="polite" />
      <div ref={urgentRef} className={styles.srOnly} role="alert" aria-live="assertive" />
    </>
  );
};

/** Says things in the regions of the modal that is open on top, else in those of the page. */
export const AnnouncerProvider = ({ children }: { children: React.ReactNode }) => {
  const openRef = useRef<readonly Regions[]>([]);
  const register = useCallback((regions: Regions) => {
    openRef.current = [...openRef.current, regions];
    return () => {
      openRef.current = openRef.current.filter((other) => other !== regions);
    };
  }, []);

  const announce = useMemo<Announce>(() => {
    const say = (text: string, urgent: boolean) => {
      const regions = openRef.current.at(-1);
      if (regions) (urgent ? regions.urgent : regions.polite).textContent = text;
    };
    return (text, urgent = false) => {
      // Emptied first and filled on the next frame, so the same text twice in a row is read twice.
      say('', urgent);
      requestAnimationFrame(() => say(text, urgent));
    };
  }, []);

  return (
    <AnnounceContext value={announce}>
      <RegionsContext value={register}>
        <LiveRegions />
        {children}
      </RegionsContext>
    </AnnounceContext>
  );
};
