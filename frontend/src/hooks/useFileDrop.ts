import { useEffect, useRef, useState } from 'react';

/** Files, or what WebKitGTK may call them while they are still outside of the drop. */
const FILE_TYPES = ['Files', 'text/uri-list'];
const hasFiles = ({ dataTransfer }: DragEvent): boolean => dataTransfer !== null && dataTransfer.types.some((type) => FILE_TYPES.includes(type));

export interface FileDropHandlers {
  onFiles: (files: File[]) => void;
  /** Files were dropped, but the browser keeps them from every page: WebKitGTK since 2.50, for safety (https://webkit.org/b/271957). */
  onWithheld?: () => void;
}

/** Files dragged over the window, wherever, and dropped on it. Answers whether some are over it now. */
export const useFileDrop = (handlers: FileDropHandlers): boolean => {
  const [isOver, setIsOver] = useState(false);
  const handlersRef = useRef(handlers);
  useEffect(() => {
    handlersRef.current = handlers;
  });

  useEffect(() => {
    /** The part under the pointer. The next one is entered before the last one is left, so leaving this one is leaving the window. */
    let under: EventTarget | null = null;
    /** Text or a picture of the page itself. */
    let isOwn = false;
    const end = () => {
      under = null;
      setIsOver(false);
    };
    const listeners: Partial<{ [Kind in keyof WindowEventMap]: (event: WindowEventMap[Kind]) => void }> = {
      dragstart: ({ target }) => {
        isOwn = true;
        // Heard at the dragged part itself: one that was taken off the page meanwhile is told the end alone, and the window nothing.
        target?.addEventListener('dragend', () => { isOwn = false; }, { once: true });
      },
      dragenter: (event) => {
        under = event.target;
        if (isOwn || !hasFiles(event)) return;
        // Taken here, too, not only in `dragover`: WebKitGTK gives a drop only to a page that took the last movement, and one into another part of the page is told by this event alone.
        event.preventDefault();
        setIsOver(true);
      },
      dragleave: (event) => {
        if (event.target === under) end();
      },
      drop: (event) => {
        end();
        if (isOwn) return;
        const files = Array.from(event.dataTransfer?.files ?? []);
        if (files.length > 0) handlersRef.current.onFiles(files);
        else if (hasFiles(event)) handlersRef.current.onWithheld?.();
      },
    };
    const entries = Object.entries(listeners) as [string, EventListener][];
    entries.forEach(([kind, handler]) => window.addEventListener(kind, handler));
    return () => entries.forEach(([kind, handler]) => window.removeEventListener(kind, handler));
  }, []);
  return isOver;
};
