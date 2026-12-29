import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useAnnounce } from '../components/Announcer/useAnnounce';
import type { Bookmark } from '../types/api';
import type { Block, DocumentId } from '../types/document';
import { pressAnswer } from '../utils/bookmarkPress';
import { signStateOf } from '../utils/bookmarkText';
import { movedSentence } from '../utils/movedSentence';
import { noteToKeep } from '../utils/noteText';
import { keepUnsaved, keepUntilSaved, setOpenDraft, takeLeftNote } from './leftNotes';
import type { LeftNote, TypedNote } from './leftNotes';
import type { Bookmarks } from './useBookmarks';

/** What is typed is saved this long after the last letter, also while the card stays open. */
const SAVE_AFTER_MS = 2000;

/** The card of one bookmark. */
export interface NoteCardState {
  sentenceId: number;
  /** Under its sentence, or in the middle of the window (opened from the list, where the book doesn't move). */
  place: 'text' | 'dialog';
  isWriting: boolean;
  /** What the field starts with. */
  startText: string;
  /** Why what is typed could not be saved. */
  problem: string | null;
  /** It closes as soon as the note is saved. */
  isClosing: boolean;
}

/** What was just done, with a way back. */
export type BookmarkMessage = { id: number } & (
  | { kind: 'bookmarked'; sentenceId: number }
  | { kind: 'noteSaved'; sentenceId: number; before: string; saved: string }
  | { kind: 'deleted'; sentenceId: number; bookmark: Bookmark }
);

/** `Omit` for each shape of the union. */
type NewMessage = BookmarkMessage extends infer Message ? Message extends BookmarkMessage ? Omit<Message, 'id'> : never : never;

export interface NoteCard {
  card: NoteCardState | null;
  message: BookmarkMessage | null;
  /** The sign, B, or "Bookmark" in the ⋯ panel. */
  press: (sentenceId: number) => void;
  /** "Note…" in the list. */
  openInDialog: (bookmark: Bookmark) => void;
  /** A note that could not be saved after its card was gone. */
  openLeftNote: (note: LeftNote) => void;
  edit: () => void;
  write: (text: string) => void;
  /** Saves what is typed. The card stays open if that fails. */
  close: () => void;
  /** The reader goes somewhere else: the card goes at once and the note is saved behind it. */
  leave: () => void;
  removeBookmark: () => void;
  /** Of the message. */
  addNote: () => void;
  undo: () => void;
}

interface Draft {
  sentenceId: number;
  /** The note when the card was opened: what Undo brings back. No note is ''. */
  before: string;
  /** The note as the server has it, as far as it has answered. */
  saved: string;
  /** The note that was sent last. */
  sent: string;
  /** To that: null, or why it was refused. */
  answer: Promise<string | null>;
  text: string;
  /** Refused and told, so closing the window a second time closes it. */
  refusedText: string | null;
}

const newDraft = (sentenceId: number, note: string, text: string): Draft => ({ sentenceId, before: note, saved: note, sent: note, answer: Promise.resolve(null), text, refusedText: null });

/** Also when it is on its way, or something else still is. */
const isUnsaved = (draft: Draft): boolean => {
  const note = noteToKeep(draft.text);
  return note !== draft.sent || note !== draft.saved;
};
const typedIn = (documentId: DocumentId, draft: Draft): TypedNote => ({ documentId, sentenceId: draft.sentenceId, before: draft.saved, note: noteToKeep(draft.text) });

/** Writing and reading a bookmark's note: which card is open, when what is typed is saved, and what can be undone. With another text (`blocks`) it goes along with its sentence. */
export const useNoteCard = (documentId: DocumentId, blocks: readonly Block[], bookmarks: Bookmarks): NoteCard => {
  const announce = useAnnounce();
  const { items, saveNote } = bookmarks;
  const [card, setCard] = useState<NoteCardState | null>(null);
  const [message, setMessage] = useState<BookmarkMessage | null>(null);
  const messageIdRef = useRef(0);
  /** Outside React's state: a letter must not draw the reader again. */
  const draftRef = useRef<Draft | null>(null);
  const timerRef = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  /** Whether the bookmark of the message "Bookmarked" is a new one, once the server has said so. */
  const markedRef = useRef<Promise<boolean>>(Promise.resolve(false));

  const bookmarkOf = (sentenceId: number) => items.find((item) => item.sentenceId === sentenceId);

  const show = useCallback((next: NewMessage) => {
    messageIdRef.current += 1;
    setMessage({ ...next, id: messageIdRef.current });
  }, []);

  const saveDraft = useCallback((draft: Draft): Promise<string | null> => {
    clearTimeout(timerRef.current);
    const note = noteToKeep(draft.text);
    // Compared with what is on its way, not with what has arrived: that would let a save under way undo what was typed since.
    if (note === draft.sent) return draft.answer;
    draft.sent = note;
    draft.answer = saveNote(draft.sentenceId, note).then((problem) => {
      if (problem === null) draft.saved = note;
      // The server still has the one before, and the next try sends it again.
      else if (draft.sent === note) Object.assign(draft, { sent: draft.saved, answer: Promise.resolve(null) });
      keepUnsaved();
      return problem;
    });
    return draft.answer;
  }, [saveNote]);

  const tellSaved = useCallback(({ sentenceId, before, saved }: Draft) => {
    if (saved === before) return;
    show({ kind: 'noteSaved', sentenceId, before, saved });
    announce('Note saved');
  }, [show, announce]);

  const saveNow = useCallback(async () => {
    const draft = draftRef.current;
    if (draft === null) return;
    const problem = await saveDraft(draft);
    if (draftRef.current === draft) setCard((shown) => (shown === null || shown.problem === problem ? shown : { ...shown, problem }));
  }, [saveDraft]);

  const write = useCallback((text: string) => {
    if (draftRef.current === null) return;
    draftRef.current.text = text;
    keepUnsaved();
    clearTimeout(timerRef.current);
    timerRef.current = setTimeout(() => void saveNow(), SAVE_AFTER_MS);
  }, [saveNow]);

  const close = useCallback(async (): Promise<boolean> => {
    const draft = draftRef.current;
    if (draft === null) return true;
    if (isUnsaved(draft)) {
      setCard((shown) => shown && { ...shown, isClosing: true });
      const problem = await saveDraft(draft);
      if (draftRef.current !== draft) return problem === null;
      if (problem !== null) {
        setCard((shown) => shown && { ...shown, problem, isClosing: false });
        return false;
      }
    }
    draftRef.current = null;
    setCard(null);
    tellSaved(draft);
    return true;
  }, [saveDraft, tellSaved]);

  const leave = useCallback(() => {
    const draft = draftRef.current;
    if (draft === null) return;
    draftRef.current = null;
    setCard(null);
    const saving = saveDraft(draft);
    void (isUnsaved(draft) ? keepUntilSaved(() => typedIn(documentId, draft), saving) : saving).then((problem) => {
      if (problem === null) tellSaved(draft);
    });
  }, [documentId, saveDraft, tellSaved]);

  useEffect(() => leave, [leave]);

  const blocksRef = useRef(blocks);
  useLayoutEffect(() => {
    const before = blocksRef.current;
    if (before === blocks) return;
    blocksRef.current = blocks;
    // Its "Undo" would change another sentence now.
    setMessage(null);
    const draft = draftRef.current;
    if (draft === null) return;
    const sentenceId = movedSentence(before, blocks, draft.sentenceId);
    if (sentenceId === null || sentenceId === draft.sentenceId) return;
    draft.sentenceId = sentenceId;
    // The field is another one there, and starts with what was typed.
    setCard((shown) => shown && { ...shown, sentenceId, startText: draft.text });
  }, [blocks]);

  const finishForWindow = useCallback(async (): Promise<boolean> => {
    const draft = draftRef.current;
    const isTold = draft !== null && draft.refusedText === draft.text;
    const isClosed = await close();
    if (!isClosed && draft !== null) draft.refusedText = draft.text;
    return isClosed || isTold;
  }, [close]);

  const isOpen = card !== null;
  const isWriting = card?.isWriting ?? false;
  useEffect(() => {
    if (!isOpen) return;
    setOpenDraft({
      isWriting,
      unsaved: () => {
        const draft = draftRef.current;
        return draft !== null && isUnsaved(draft) ? typedIn(documentId, draft) : null;
      },
      finish: finishForWindow,
    });
    // Another window in front: who knows what comes next.
    const save = () => void saveNow();
    window.addEventListener('blur', save);
    return () => {
      window.removeEventListener('blur', save);
      setOpenDraft(null);
    };
  }, [isOpen, isWriting, documentId, finishForWindow, saveNow]);

  const open = (sentenceId: number, place: NoteCardState['place'], isWriting: boolean, left?: LeftNote, note = bookmarkOf(sentenceId)?.note ?? '') => {
    leave();
    const startText = left ? left.note : note;
    draftRef.current = newDraft(sentenceId, note, startText);
    setCard({ sentenceId, place, isWriting, startText, problem: left?.problem ?? null, isClosing: false });
    setMessage((shown) => (shown?.sentenceId === sentenceId ? null : shown));
  };

  const add = (sentenceId: number) => {
    // Pressed again soon after it was deleted, a bookmark is back with its note.
    if (message?.kind === 'deleted' && message.sentenceId === sentenceId) {
      undo();
      return;
    }
    if (bookmarks.deleted?.sentenceId === sentenceId) {
      bookmarks.undoInList();
      return;
    }
    show({ kind: 'bookmarked', sentenceId });
    const { current: id } = messageIdRef;
    markedRef.current = bookmarks.add(sentenceId).then((marked) => {
      if (marked?.isNew) return true;
      setMessage((shown) => (shown?.id === id ? null : shown));
      const draft = draftRef.current;
      const isInTheWay = draft !== null && (draft.sentenceId !== sentenceId || isUnsaved(draft));
      // It was there already, so its card opens, as after a press on it.
      if (marked && messageIdRef.current === id && !isInTheWay) open(sentenceId, 'text', marked.bookmark.note === undefined, undefined, marked.bookmark.note ?? '');
      return false;
    });
  };

  const press = (sentenceId: number) => {
    const bookmark = bookmarkOf(sentenceId);
    const answer = pressAnswer(signStateOf(bookmark), card?.sentenceId === sentenceId);
    switch (answer) {
      case 'close': void close(); return;
      case 'save':
        leave();
        add(sentenceId);
        return;
      default: open(sentenceId, 'text', answer === 'write');
    }
  };

  const edit = () => {
    const draft = draftRef.current;
    if (draft === null) return;
    // It may have changed since the card was opened: a backup was restored.
    const note = bookmarkOf(draft.sentenceId)?.note ?? '';
    draftRef.current = newDraft(draft.sentenceId, note, note);
    setCard((shown) => shown && { ...shown, isWriting: true, startText: note });
  };

  const removeBookmark = () => {
    const draft = draftRef.current;
    if (draft === null) return;
    clearTimeout(timerRef.current);
    draftRef.current = null;
    setCard(null);
    const { sentenceId } = draft;
    const bookmark = bookmarkOf(sentenceId);
    const note = card?.isWriting ? noteToKeep(draft.text) : bookmark?.note;
    if (bookmark !== undefined) void bookmarks.remove(sentenceId);
    // It was refused, because the book has too many or the disk is full.
    else if (!note) return;
    show({ kind: 'deleted', sentenceId, bookmark: { createdAt: new Date().toISOString(), ...bookmark, sentenceId, note: note || undefined } });
  };

  const undo = () => {
    if (message === null) return;
    setMessage(null);
    switch (message.kind) {
      case 'bookmarked':
        void markedRef.current.then((isNew) => {
          if (isNew) void bookmarks.remove(message.sentenceId);
        });
        break;
      case 'deleted': void bookmarks.bringBack(message.bookmark); break;
      case 'noteSaved': {
        const { sentenceId, before, saved } = message;
        announce('The note is as it was before');
        void keepUntilSaved(() => ({ documentId, sentenceId, before: saved, note: before }), saveNote(sentenceId, before));
      }
    }
  };

  const openLeftNote = (note: LeftNote) => {
    takeLeftNote(note);
    open(note.sentenceId, 'text', true, note);
  };

  return {
    card,
    message,
    press,
    openInDialog: (bookmark) => open(bookmark.sentenceId, 'dialog', bookmark.note === undefined),
    openLeftNote,
    edit,
    write,
    close: () => void close(),
    leave,
    removeBookmark,
    addNote: () => {
      if (message !== null) open(message.sentenceId, 'text', true);
    },
    undo,
  };
};
