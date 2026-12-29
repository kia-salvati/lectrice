import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { RefObject } from 'react';
import { flushSync } from 'react-dom';
import { heardChanged, writeTextLook } from '../../hooks/appearance';
import { openText } from '../../hooks/openText';
import type { OpenText } from '../../hooks/openText';
import { useIsListening } from '../../player/playerStore';
import type { Block } from '../../types/document';
import { sectionOf, textSections } from '../../utils/textSections';
import type { TextSection } from '../../utils/textSections';
import { placeSignsAgain } from './usePlacedSigns';

const NONE: ReadonlySet<number> = new Set();

interface SectionedText { sections: readonly TextSection[]; built: ReadonlySet<number>; }

/** Which parts of the text are on the page: at first those around the needed blocks (what is read, an open card), the rest a moment later, piece by piece. `isHeard`: this book is the one in the player. */
export const useSectionedText = (articleRef: RefObject<HTMLElement | null>, blocks: readonly Block[], neededBlocks: readonly number[], isHeard: boolean): SectionedText => {
  const sections = useMemo(() => textSections(blocks), [blocks]);
  const [built, setBuilt] = useState(NONE);
  const textRef = useRef<OpenText | null>(null);
  const isListening = useIsListening();
  const isListeningRef = useRef(isListening);
  useEffect(() => {
    isListeningRef.current = isListening;
  });
  const isHeardRef = useRef(isHeard);
  useLayoutEffect(() => {
    if (isHeardRef.current === isHeard) return;
    isHeardRef.current = isHeard;
    // Still before the page is drawn. In here React couldn't build a section that is missing.
    queueMicrotask(heardChanged);
  }, [isHeard]);

  const missing = neededBlocks
    .map((blockIndex) => sectionOf(sections, blockIndex))
    .flatMap((index) => (index < 0 ? [] : [index - 1, index, index + 1]))
    .filter((index) => index in sections && !built.has(index));
  if (missing.length > 0) setBuilt(new Set([...built, ...missing]));

  useLayoutEffect(() => {
    const article = articleRef.current;
    const ruler = article?.querySelector<HTMLElement>('[data-text-width]');
    if (!article || !ruler) return;
    const text = openText({
      sections,
      elements: Array.from(article.querySelectorAll<HTMLElement>('[data-text-section]')),
      ruler,
      build: (index) => flushSync(() => setBuilt((before) => new Set([...before, index]))),
      writeLook: (section) => {
        writeTextLook(section, isHeardRef.current);
        placeSignsAgain(section);
      },
      isListening: () => isListeningRef.current,
    });
    textRef.current = text;
    return () => {
      text.close();
      textRef.current = null;
    };
  }, [articleRef, sections]);

  useLayoutEffect(() => built.forEach((index) => textRef.current?.finish(index)), [built, sections]);

  return { sections, built };
};
