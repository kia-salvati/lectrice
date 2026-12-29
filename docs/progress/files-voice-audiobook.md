# Files from outside, a lost voice, "Make an audiobook…" (package W2c, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §1.2, §1.5, §1.7, §1.9, §5.4. It goes on from `small-player.md`.

## PDFs that come in (`hooks/useImportQueue.ts`, `components/AddedNews/`)
- "garden.pdf was added · Open", "garden.pdf is already in your library · Open", "3 PDFs were added. 2 were in your library already." For 8 seconds, in the corner where cards stand; in the open settings above their small player. At the top of the window while a note is written.
- **One from the file manager** is shown on every screen as soon as it is in the library. A question that is open keeps its place: the book comes when it is answered. While a note is written there is only the message. What counts is the moment the import ends.
- **Several** only tell it and move nobody, the first-run screen neither. At the start of the app they lead to the library, as before.
- Order in the corner: a refused command, Undo, PDFs that failed, "was added" (it goes by itself), an export, the rest.

## What a dialog covers (`hooks/openDialogs.ts`)
Every `ModalDialog` counts itself: a `question`, or with `isNotice` a window that stands above whatever page is there. The settings don't count. Viewers and the chapters sheet count, too: `page-review-cures.md`.
- `useIsAsked()`: nobody is taken away from a question. `useIsCovered()`: messages below can't be pressed, so their time stands still (`useGoesAfter`).
- Every modal has two live regions of its own; the announcer speaks through the one on top. New dialogs that don't use `ModalDialog` or `ViewerDialog` need `<LiveRegions />`.
- `NewsInDialog` draws in the settings what the player tells, then other messages, given as its children.

## A lost voice (desktop)
- `useSpeech(version, loadAgain)`: `engine.bring()` loads it again, null where that can't be. `isComing`: an answer about the engine is on its way. Nothing calls `bring` but a person's press.
- Play without a voice: `usePlayback` waits ("Preparing audio…") until `canPlay`, or until nothing is coming any more. Pause ends the wish, not the loading. The end of a note or a voice sample never loads the voice.
- `goOnWithVoice()` is "Try again": the book reads on if the voice was lost while it was read. The window, the book's banner, the setup screen and the settings all use it.
- `useNoVoiceDialog` opens the one window for each loss and each failed try. The setup screen says the same in its place. While a note is written it waits. "Download the voice again" leads to the setup screen, which shows the download; it isn't offered for `memory` and `program`, where it can't help.
- An export that was paused by it is `waitingForVoice`: nothing to press but Cancel.

## An audiobook without its book
`AudiobookDialog` has the reader's export panel; both take what they need from `exportContext()`. "Open book" on an export's message opens it when another book is in the player. The length is told for a new book and for the heard one; of others only what is left is known (`bookSeconds: null`).

## Tried in Chrome with the mock and a stand-in for the shell
A file from outside in a book, library, settings, first-run screen, under a question and beside a note, and at the start with and without a voice; the voice lost while reading, paused, over the settings; a try that works and one that fails, from the window, with Space in the book and in the library; the dialog and the export's message. At 1100 × 760 and 720 × 540, with letters of 200 %, light and dark.
Not tried: the real window with WebKitGTK, the real shell, Windows, a screen reader.

## The window closes while somebody types (desktop)
`desktop/utils/keysArrived.ts`: the shell's question overtakes letters that the web view still hands to the page one by one. So the note is saved only after 200 ms without a key or an input, at most after 1 s; the shell waits 2 s for the answer.
