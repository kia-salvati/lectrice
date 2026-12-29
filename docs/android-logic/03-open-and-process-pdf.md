# 03 · Open and process a PDF

Status: **spike** (whether long imports get page progress depends on the M1 import time; the rest is decided).

## 1. Goal

Get a PDF into the library **once**: copy it from wherever the user picked it, let the shared Rust cleaner turn it into
the reading view (same result as the desktop for the same file and cleaner version), and save it keyed by the SHA-256 of its
bytes. Then the book opens, or a message says that it is there: nobody is taken away from what he does, and no voice stops.

## 2. User flow

1. Entry points:
   - Library's **Open PDF** button → "PDF book" → the system picker (`OpenDocument`, `application/pdf`).
   - **"Open with Lectrice"** (`ACTION_VIEW`) or **"Share to Lectrice"** (`ACTION_SEND`) from another app with a PDF. The
     Library comes to the front and asks first: 'Import "{file}"?' (§3.5).
2. The Library has an **importing row** first under Recent: placeholder tile, the file name, an indeterminate 4 dp bar,
   "Reading… cleaning text" (L3) and "Cancel". The user can go to any other screen meanwhile, or leave the app.
3. Success → the book **opens by itself, or a message tells of it** (§3.4): "{file} was added" or "Already in your library",
   both with "Open". It opens at its saved place, or at the start; paused, or only shown while another book is listened to.
4. Failure → the importing row disappears, and the L4 error sheet says why ("Can’t read this PDF", the per-error text, "OK").
   On another screen a word leads there; outside the app it is a notification (§3.7).

## 3. Rules & logic

### 3.1 Copy, then import

1. Read `OpenableColumns.DISPLAY_NAME` and `SIZE` from the content resolver. Name missing → "document.pdf".
2. **Size limit 200 MB** (`import_max_mb`): if `SIZE` is known and larger → `UploadTooLarge` at once, nothing copied.
3. **Space check:** free (allocatable) ≥ `2 × size + 50 MB` (the temp copy + the library's saved copy + its JSON). Else
   `StorageFull`, with "Free up about {2 × size + 50} MB" in the text.
4. Stream the content into `cacheDir/import/<uuid>.pdf`, counting bytes; stop with `UploadTooLarge` past 200 MB (size may
   have been unknown); a write failure for lack of space → `StorageFull`; the resolver failing to open/read →
   `FileUnreadable` (core C26).
5. Call `import_pdf(path, displayName)` (Rust: magic bytes, SHA-256, lookup, else read → clean → split → save; touches
   `lastOpenedAt`).
6. **Always delete the temp file** (`finally`).
7. No persistable URI permission is kept: the core saved its own copy (`library/<docId>/original.pdf`).

### 3.2 One at a time

- Imports run **one at a time** in a FIFO queue (cleaning a 400-page book takes seconds and uses one CPU core heavily). Each
  queued file has its own row; queued ones read "Waiting…". At most 20 files are in the queue; for the next one the Library says
  "Too many files are waiting. Try again when these are done."
- An import may run while speech is being made (the speech worker is its own thread). They are not coordinated; playback
  may slow a little during a big import (accepted; the spike measures import time with nothing else running).
- The queue belongs to the app, not to a screen. While it has work, the work service holds the app with a notification "Adding
  a PDF" (without the file's name), so an import goes on when the user leaves the app or swipes it away.

- **Cancel (user 2026-12-22):** every import row, running or waiting, has a Cancel button. The row goes at once and nothing of the PDF
  stays (temp file, library folder, worker process); the next import starts when the cancelled one has ended. System back on the Library
  still leaves the app, and imports go on. Copies of a killed app's imports are deleted at the next start.

### 3.3 Progress

- v1: **indeterminate** bar with "Reading… cleaning text".
- **Conditional (spike M-h):** if the largest book's import on the S10+ takes **> 15 s**, core change C20 adds page progress:
  determinate bar + "Page 120 of 214" (L3b), then "Cleaning text" for the final step. Updates at most every 250 ms.

### 3.4 Which book opens by itself, and which is only told

| The file came | It opens by itself | Else |
|---|---|---|
| from the picker | if the Library is on the screen and no book is listened to (or about to be) | message |
| from another app, after its question | on **every** screen; the book that is heard reads on | message |

Only the message, whichever way it came:

- while something covers the screen: a sheet, a question, a viewer, the import menu, the open Listen view, a note that is written;
- while the export page is open that was opened from the Library (file 10 §3.13);
- while the keyboard is up;
- when several files were added together, or another one still waits, runs or is asked about.

What a book does that opens is a look: file 25 §3.1. The message with "Open": file 25 §3.6. Several files are one message, "2 PDFs
were added", without "Open". There is no word about a book that opens, also not that it was there already.

- **The app isn't in front** when an import ends: the same is decided when the user comes back, with what is true then. Two or
  more that became ready meanwhile are only told.
- **Its window is gone for good:** neither. The book is in the Library.

**Opening a book** (from the Library, a message or by itself):

1. `get_document(id)` off the main thread (it also touches `lastOpenedAt`). The player knows the wish from the press on, also
   while the text still loads (file 25 §3.2).
2. **Re-clean:** if the summary's `cleaner_version` (C27) is older than `current_cleaner_version()`, the core re-cleans
   from the saved PDF during this call. The reader then shows **new** "Updating this book's text…" (centred, indeterminate
   bar, Cancel) instead of the text until it returns. Cancel and system back leave to the Library and end the update: the
   book stays as it was, and its next opening updates it. When the update fails (too little memory, no PDF reader), the core
   opens the book as it was saved and tries again the next time.
3. Map the records to UI models **once per open**, off the main thread (spec §12), then show the reader at the saved
   sentence (file 13).
4. Target: < 1 s for a 400-page book after its first import (spec §13; the spike measures `get_document`, and if it's >
   1.5 s, paging `get_document_blocks` is added, spec §5.3).

**The text of a book changes while it is heard or shown.** Adding its PDF again can repair a damaged book or clean it anew;
opening an outdated book cleans it anew, too. The core moves the place, the bookmarks and the notes to their sentences.

- **Heard:** the player reads the book again before anybody is told of the import. It goes on at the same sentence, or where the
  core has moved the place, and playing or paused stays as it was. If nothing has changed, not even the sentence begins again.
- **Shown:** the page takes the new text at the moved place, in the heard book together with the player. A bookmark's open note
  stays open. What could be undone at a sentence of the old text isn't offered any more, nor is the way back after a jump.
- A book that couldn't be read until now opens in its reader.
- "End of chapter" goes off, with a word, if the new text has no chapters (file 15 §3).
- An audiobook file that is linked to the book is matched with the new text (file 23 §3.6).

### 3.5 Intents and the question

- Manifest: `ACTION_VIEW` and `ACTION_SEND` with `mimeType="application/pdf"` on `MainActivity` (`launchMode singleTask`,
  so a second intent goes to `onNewIntent`).
- Taken are only `content:` files of other apps with the type of a PDF (or of an audiobook, file 23). `ACTION_SEND` with several
  files (`SEND_MULTIPLE`) is not handled in v1.
- **Nothing is copied or read before the user says yes.** The Library comes to the front with 'Import "{file}"?', "Another app
  sent this PDF to Lectrice. Import it only if you asked for it.", "Not now" and "Import". After that it is imported like a
  picked file. The voice reads on under the question.
- Several files are asked about one after the other, at most five wait. Larger letters in Android don't lose a file that is
  still being asked about.
- If the first run hasn't finished (no model, S1 showing), the import still happens; the pill shows "Voice not installed".

### 3.6 Error texts (L4 sheet; first brief §10.1)

| Name | Text |
|---|---|
| `PdfNoText` | "“scan-2019.pdf” is a scanned image with no text inside, so there's nothing to read aloud. Lectrice can't read scans yet." |
| `PdfEncrypted` | "“report.pdf” is password-protected. Save an unprotected copy in another app and try again." |
| `UploadTooLarge` | "“atlas.pdf” is 312 MB. Lectrice opens PDFs up to 200 MB." (size unknown: **new** "“atlas.pdf” is larger than 200 MB, the most Lectrice opens.") |
| `PdfInvalid` | "“file.pdf” looks damaged or isn't a PDF." |
| `StorageFull` | "Your phone is out of space. Free up about 400 MB and try again." (the real number) |
| `FileUnreadable` | "“file.pdf” couldn't be opened. If it's in a cloud folder, download it first and try again." |
| `UploadMissingFile` (0 bytes) | "“file.pdf” is empty. Download or copy it again and try once more." |
| `PdfTooComplex` | "“file.pdf” is too long or too complex to open on this phone." |
| `PdfReadFailed` | "“file.pdf” needed more memory or time than Lectrice allows for a PDF, so reading it was stopped." |
| `NotEnoughMemory` | "There isn’t enough free memory to open “file.pdf” now. Close other apps and try again." |
| `PdfReaderMissing` | "A part of Lectrice that reads PDFs is missing. Reinstall Lectrice and try again." |
| anything else | "Something went wrong." (`Internal`) |

The file name shown is the display name, in curly quotes; it's never logged.

### 3.7 When a file can't be added

The voice goes on, whatever happens to the file.

| The user is | What tells him |
|---|---|
| in the Library | the L4 sheet |
| on another screen | the message "A PDF couldn’t be added. The library says why." (4 s, file 25 §3.6); the sheet waits in the Library |
| outside the app, also after a swipe | a notification "A PDF couldn’t be added" (or "2 PDFs couldn’t be added") / "Add it again in Lectrice to see why.", without the file's name |

- Several failures share one sheet, "Can’t read these PDFs", with a line for each. It stays until "OK", also when a good file is
  added meanwhile. Once it could be read (1.5 s on the screen), it also goes when the user adds the next file.
- When the app is opened again the sheet is there, as long as Android hasn't ended its process, and the notification goes.

## 4. States

| State | What shows |
|---|---|
| Loading | L3 row (indeterminate) or L3b (conditional page progress); "Updating this book's text…" for a re-clean |
| Queued | row with "Waiting…" |
| Added, not opened | the message with "Open" (§3.4) |
| Error | L4 sheet, message or notification (§3.7) |
| Offline | no difference |
| Slow phone | the same row; a PDF that takes too long fails with `PdfReadFailed` |

## 5. Edge cases

- **Same file under another name:** same SHA-256 → already in the library; no second book.
- **A book removed a moment ago** (inside the undo window, file 21 §3.5): the core restores it instead of cleaning it again
  (`restore_document`, C28), it isn't deleted any more, and the undo snackbar goes. After the purge it is
  an ordinary first import.
- **Same book, a different edition/file:** different hash → a second library entry (expected).
- **User leaves the app mid-import:** it goes on (§3.2). If Android ends the process all the same, the import is lost without a
  word (the temp file is in `cacheDir`, cleaned at next start); the user picks again.
- **Without the permission for notifications** nobody hears of a failure after a swipe until the app is opened again.
- **A file that isn't a PDF:** `PdfInvalid` (the core checks `%PDF-`).
- **PDF with a text layer but no sentences after cleaning:** `PdfNoText`.
- **Picking while another import runs:** queued (§3.2).
- **Re-clean changes sentence ids:** the core moves the place and the bookmarks to their sentences (file 13 §3.6).
- **A cloud file (Drive) not yet downloaded:** the resolver downloads it while we read (may be slow) or fails →
  `FileUnreadable`.

## 6. Where it lives

| Piece | Module |
|---|---|
| Picker launcher, intent handling | `app` (`MainActivity`, `OpenScreens`) → `IncomingFiles` / `IncomingRules` (`core:model`) → the question in `LibraryViewModel` |
| `LibraryRepository.importPdf` (copy, checks, `import_pdf`, temp cleanup) | `core:data` |
| Import queue and its failures: `ImportQueue` · rows and error sheet | `core:model` · `LibraryViewModel` |
| Whether an added book opens or is told; the new text of a book that is open: `ImportedBooks` | `app` |
| Service and notifications | `core:work` (`WorkCenter`, `BackgroundWorkService`) |
| Rust | `import_pdf`, `get_document` (existing); **new** C26 `FileUnreadable`, C27 `cleaner_version`; **conditional** C20 progress |

## 7. Data and persistence

- Core: `library/<docId>/original.pdf`, `document.json`, `meta.json` (web spec §6), under `filesDir/lectrice/`.
- Temp: `cacheDir/import/<uuid>.pdf`, deleted after each import and swept at app start.
- No cloud backup. What a move to a new phone takes along: file 17 §3.7.

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Clean once, keyed by SHA-256; same cleaner as the desktop | user | 2026-10-06 |
| 200 MB limit | web spec / spec §9 | 2026-10-21 |
| Imports one at a time, FIFO | Opus | 2026-10-24 |
| ~~Don't auto-open the reader if the user moved on; snackbar "Ready: …" instead~~ → §3.4: a file from another app opens on every screen, a picked one only in the Library while nobody listens; else a message with "Open" | user (file from another app) + Opus | 2026-12-25 / 26 |
| Only the message while a sheet, a question, a viewer, the Listen view or the keyboard is there, or several files came | Opus | 2026-12-26 |
| No WorkManager for imports; the work service keeps them alive | Opus | 2026-10-24 / 2026-12-25 |
| `FileUnreadable` as a new registry name | Opus (core C26) | 2026-10-24 |

Open (spike): page progress for long imports (C20).

## 9. Done when

- [ ] Picking an invented test PDF imports it and opens the reader while nobody listens; while a book is read, only the message
      comes. The temp file is gone afterwards.
- [ ] Picking it again (renamed copy) opens at the saved place, or says "Already in your library".
- [ ] "Open with Lectrice" from a file manager asks, imports and opens on every screen, and the voice reads on.
- [ ] Each row of §3.7; two files at once give one message.
- [ ] The PDF of the heard book added again while it reads: no gap.
- [ ] Each L4 text appears for: an invented scan (no text), an encrypted invented PDF, a 201 MB file, a text file renamed
      `.pdf`, a full disk (test hook), a revoked URI.
- [ ] Two picks in a row: the second waits with "Waiting…" and then imports.
- [ ] Bumping the cleaner version (debug hook) shows "Updating this book's text…" once, then the text.
- [ ] Release logs show the document id, page/block/sentence counts and duration, never the file name.

## 10. Design screens

L3, L3b, L4. L6 (the old snackbar over the reader) is gone: see file 25 §3.6.
