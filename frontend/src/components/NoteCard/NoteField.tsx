import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { fitNote, roomLeftText } from '../../utils/noteText';
import { useAnnounce } from '../Announcer/useAnnounce';
import styles from './NoteCard.module.css';

interface NoteFieldProps {
  startText: string;
  /** Why what is typed could not be saved. */
  problem: string | null;
  isReadOnly: boolean;
  /** Every change; the field keeps the text itself, so a letter draws nothing else again. */
  onWrite: (text: string) => void;
  /** Somebody goes on writing: the reading should wait. */
  onFocus: () => void;
}

/** Opens with the cursor at the end of the text. */
export const NoteField = ({ startText, problem, isReadOnly, onWrite, onFocus }: NoteFieldProps) => {
  const announce = useAnnounce();
  const [text, setText] = useState(startText);
  const fieldRef = useRef<HTMLTextAreaElement>(null);
  /** Where the cursor belongs after a text that was cut. */
  const caretRef = useRef<number | null>(null);
  /** The window lost the focus, not the field: coming back is not a new start. */
  const isWindowAwayRef = useRef(false);
  const counterId = useId();
  const problemId = useId();
  const roomLeft = roomLeftText(text);

  // After a dialog around it has opened itself and put the focus on its first button.
  useEffect(() => {
    const field = fieldRef.current;
    field?.focus({ preventScroll: true });
    field?.setSelectionRange(field.value.length, field.value.length);
  }, []);

  useLayoutEffect(() => {
    if (caretRef.current === null) return;
    fieldRef.current?.setSelectionRange(caretRef.current, caretRef.current);
    caretRef.current = null;
  }, [text]);

  const change = (field: HTMLTextAreaElement, isComposing: boolean) => {
    // An input method would lose its place if the text changed under it. What is too much goes when it is done.
    const fitted = isComposing ? { text: field.value, caret: 0 } : fitNote(field.value, field.selectionStart);
    if (fitted.text !== field.value) {
      caretRef.current = fitted.caret;
      // Also when this leaves the text as it was, and React has nothing to draw.
      field.value = fitted.text;
      field.setSelectionRange(fitted.caret, fitted.caret);
      announce(roomLeftText(fitted.text) ?? '');
    }
    setText(fitted.text);
    onWrite(fitted.text);
  };

  return (
    <>
      <textarea
        ref={fieldRef}
        className={styles.field}
        aria-label="Note"
        placeholder="Write a note"
        dir="auto"
        rows={3}
        value={text}
        readOnly={isReadOnly}
        aria-invalid={problem !== null}
        aria-describedby={[problem === null ? '' : problemId, roomLeft === null ? '' : counterId].join(' ').trim() || undefined}
        onChange={(event) => change(event.target, event.nativeEvent instanceof InputEvent && event.nativeEvent.isComposing)}
        onCompositionEnd={(event) => change(event.currentTarget, false)}
        onFocus={() => {
          if (!isWindowAwayRef.current) onFocus();
          isWindowAwayRef.current = false;
        }}
        onBlur={(event) => {
          isWindowAwayRef.current = document.activeElement === event.target;
        }}
      />
      {roomLeft !== null && <span id={counterId} className={styles.counter}>{roomLeft}</span>}
      {problem !== null && <p id={problemId} className={styles.problem} role="alert">{problem}</p>}
    </>
  );
};
