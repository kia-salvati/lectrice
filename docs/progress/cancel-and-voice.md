# Cancel while a PDF opens, one voice for every book (2026-12-22)

Branches: core and UI `feature/cleaner-order-images`, desktop and Android `feature/images`. Nothing pushed. Design of the cancel:
`docs/2026-12-21-pdf-process-spec.md` §11.

## The voice
**Cause.** Desktop and web kept the choice only in the open reader (`useVoices` in `ReaderPage`), and every reader started with the server's
default. Reproduced in the page before the change: pick Emma, open another book: Heart. The phone stored the choice per book
(`voice.<docId>`); another book started with Settings' default.

**Now.** The voice picked last is used for every book, also after a restart; Heart until one is picked. Desktop and web: `lectrice.voice` in
the page's `localStorage`, as the read-aloud switches. Phone: the existing `defaultVoice` setting, which the reader now changes, too; the
open book follows a change in Settings. A voice the model lacks: Heart, without an error, and the choice stays saved.

**Dependents looked at**
- Audio cache, read-ahead, Prepare: keyed or planned by voice, unchanged. Clips made ahead in the old voice stay until the size cap takes
  them, and are used again when that voice is picked again. On the phone this now also concerns other books' prepared audio.
- Export: starts from the listening voice. The phone's own choice on the export page changes only that export.
- The phone's computer helper gets the voice with each sentence, unchanged.
- Voice samples: each row plays its own voice; the "voice is ready" card still plays the default voice.
- **Playback speed has another rule and was not changed:** desktop and web start every book at 1×; the phone keeps a speed per book.

## Cancel
- **New book:** a Cancel button (phone: on each import row, also a waiting one), or Escape unless a dialog is open. The page is back at
  once; from the desktop's setup screen it goes back there. Nothing stays: worker process, pictures, PDF copy, document, temp file.
- **Update of a book ("Updating this book…"):** back to the library; text, place, audio and exports are as they were, and the next opening
  updates it. On the phone the back gesture does the same. On the library, back still leaves the app and imports go on.
- **The last moment:** a cancel counts until the import has answered, also while the book is being written. A book that was saved just before
  is in the library, whole, and the list shows it.
- **Two imports of one file** take turns, so a cancelled one can't delete the other's files (before this, it could).
- **Closing:** the app and the server cancel what runs. A killed app's leftovers go at the next start (server: after 15 minutes).

**What else depended on the changed code:** drawing missing pictures in the background (never cancelled, waits for its turn as before), an
engine reload on the desktop (it waited up to 30 s for an import; the page can cancel meanwhile), removed books inside their undo
window (cancelling the import of such a book leaves it removed), the `clean` dev command, the phone's Continue card.

## Checked
- Core with the real server, worker and a 1 032-page PDF: cancelled while reading, cleaning and drawing: 12 to 102 ms, no file and no
  process left. Also: lost connection, tab closed, page reloaded, SIGTERM, SIGKILL and the next start, two imports of one file, an update
  cancelled three times (the folder is the same byte for byte).
- The cleaned documents and pictures of 381 PDFs (the user's books and the tester's set) are the same byte for byte before and after.
- Page (mock and real server): button, Escape, twice, the same file again at once, keyboard order, focus, dark, 360 px, 200 %.
- Tests: `import_pdf`, `get_document`, `openings`, `worker.rs`, `requests`, `engine_host`, `ImportQueueTest`, `PreferencesSettingsStoreTest`,
  the FFI's `pdf_worker.rs`.

## First-run voice cards (desktop)
The model line made the cards taller, so the buttons ended at 923 px of the 814 px a 1200×860 window shows (its title bar takes 46). The
cards now show only the download size, and the notes don't repeat the build: the buttons end at 800 px. Settings keeps both sizes. The
phone's cards use the same notes.

## Not checked here
- A phone: that `:pdf` ends within the moment, the Cancel buttons at large font sizes and with TalkBack, the back gesture.
- The desktop's own webview: that it lets the page send the cancel while an upload runs. Windows at run time.
