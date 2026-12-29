export type ReaderAction = 'togglePlay' | 'previousSentence' | 'nextSentence' | 'previousParagraph' | 'nextParagraph' | 'previousChapter' | 'nextChapter' | 'goBack' | 'slower' | 'faster' | 'bookmark' | 'toggleChapters' | 'find' | 'nextFound' | 'previousFound' | 'showKeys';
export type AppAction = 'largerText' | 'smallerText' | 'usualText' | 'openSettings' | 'openPdf';
export type ShortcutAction = ReaderAction | AppAction;

interface ShortcutKey {
  /** What the key types (`event.key`), letters small: the same on every keyboard layout. */
  key: string;
  /** In the list; a second way to the same thing isn't listed. */
  label?: string;
  action: ShortcutAction;
}

export interface Shortcut {
  modifier?: 'Shift' | 'Ctrl' | 'Alt';
  keys: readonly ShortcutKey[];
  does: string;
  /** Holding the key goes on. */
  repeats?: boolean;
  /** Only in the desktop app: a browser has its own use for these, or there is nothing to open. */
  isDesktopOnly?: boolean;
}

/** Every key of the app: what the handlers listen to and what the "Keys" page shows. */
export const SHORTCUTS: readonly Shortcut[] = [
  { keys: [{ key: ' ', label: 'Space', action: 'togglePlay' }], does: 'Play or pause' },
  { keys: [{ key: 'ArrowLeft', label: '←', action: 'previousSentence' }, { key: 'ArrowRight', label: '→', action: 'nextSentence' }], does: 'Sentence', repeats: true },
  { modifier: 'Shift', keys: [{ key: 'ArrowLeft', label: '←', action: 'previousParagraph' }, { key: 'ArrowRight', label: '→', action: 'nextParagraph' }], does: 'Paragraph', repeats: true },
  { modifier: 'Ctrl', keys: [{ key: 'ArrowLeft', label: '←', action: 'previousChapter' }, { key: 'ArrowRight', label: '→', action: 'nextChapter' }], does: 'Chapter', repeats: true },
  { modifier: 'Alt', keys: [{ key: 'ArrowLeft', label: '←', action: 'goBack' }], does: 'Go back' },
  { keys: [{ key: 's', label: 'S', action: 'slower' }, { key: 'f', label: 'F', action: 'faster' }], does: 'Slower, faster', repeats: true },
  { keys: [{ key: 'b', label: 'B', action: 'bookmark' }], does: 'Bookmark, or its note' },
  { keys: [{ key: 'c', label: 'C', action: 'toggleChapters' }], does: 'Chapters' },
  { modifier: 'Ctrl', keys: [{ key: 'f', label: 'F', action: 'find' }], does: 'Find in the book, or a book in the library' },
  { keys: [{ key: 'Enter', label: 'Enter', action: 'nextFound' }], does: 'In Find: the next place', repeats: true },
  { modifier: 'Shift', keys: [{ key: 'Enter', label: 'Enter', action: 'previousFound' }], does: 'In Find: the place before', repeats: true },
  { modifier: 'Ctrl', keys: [{ key: 'o', label: 'O', action: 'openPdf' }], does: 'Open a PDF', isDesktopOnly: true },
  { modifier: 'Ctrl', keys: [{ key: '+', label: '+', action: 'largerText' }, { key: '-', label: '−', action: 'smallerText' }, { key: '=', action: 'largerText' }, { key: '0', action: 'usualText' }], does: 'Text size', repeats: true, isDesktopOnly: true },
  { modifier: 'Ctrl', keys: [{ key: ',', label: ',', action: 'openSettings' }], does: 'Settings', isDesktopOnly: true },
  { keys: [{ key: '?', label: '?', action: 'showKeys' }], does: 'This list' },
];

const isLetter = (key: string): boolean => /^[a-z]$/.test(key);

/** One letter or sign without Ctrl or Alt. Speech control types these by mistake, so they can be switched off (WCAG 2.1.4). */
export const isSingleSign = ({ modifier, keys }: Shortcut): boolean => modifier === undefined && keys.some(({ key }) => key.length === 1 && key !== ' ');

export interface KeyPress { key: string; ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean; repeat: boolean; }

/** What a key press asks for, or null. */
export const shortcutFor = (press: KeyPress, singleSignsOn: boolean): ShortcutAction | null => {
  const isCtrl = press.ctrlKey || press.metaKey;
  const pressed = press.key.length === 1 ? press.key.toLowerCase() : press.key;
  for (const shortcut of SHORTCUTS) {
    const found = shortcut.keys.find(({ key }) => key === pressed);
    if (found === undefined || isCtrl !== (shortcut.modifier === 'Ctrl') || press.altKey !== (shortcut.modifier === 'Alt')) continue;
    // Shift is part of typing "?" or "+", and of a capital letter; elsewhere it makes another shortcut.
    const shiftCounts = found.key.length > 1 || found.key === ' ' || (isCtrl && isLetter(found.key));
    if (shiftCounts && press.shiftKey !== (shortcut.modifier === 'Shift')) continue;
    if (!singleSignsOn && isSingleSign(shortcut)) continue;
    return press.repeat && !shortcut.repeats ? null : found.action;
  }
  return null;
};
