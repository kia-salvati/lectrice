/** The core's limit (`MAX_NOTE_CHARS`), counted as it counts: an emoji is one character, or a few, but never half of one. */
export const MAX_NOTE_LENGTH = 1000;
const COUNTED_FROM = 900;

export const noteLength = (text: string): number => [...text].length;

/** Takes what is too much out of what was just typed or pasted, so nothing that stood there before is cut off at the end. */
export const fitNote = (text: string, caret: number): { text: string; caret: number } => {
  const tooMuch = noteLength(text) - MAX_NOTE_LENGTH;
  if (tooMuch <= 0) return { text, caret };
  const before = [...text.slice(0, caret)];
  const kept = before.slice(0, Math.max(0, before.length - tooMuch)).join('');
  return { text: [...kept, ...text.slice(caret)].slice(0, MAX_NOTE_LENGTH).join(''), caret: kept.length };
};

/** What is left, once it is little; else null. */
export const roomLeftText = (text: string): string | null => {
  const length = noteLength(text);
  if (length < COUNTED_FROM) return null;
  const left = MAX_NOTE_LENGTH - length;
  if (left <= 0) return `No room left: a note has up to ${MAX_NOTE_LENGTH.toLocaleString('en-US')} characters`;
  return `${left} ${left === 1 ? 'character' : 'characters'} left`;
};

/** The note a field stands for; an emptied one is ''. Half an emoji, from a broken paste, would be refused with all of the note. */
export const noteToKeep = (typed: string): string => (typed.trim() === '' ? '' : typed.replace(/\p{Surrogate}/gu, ''));
