# Quality-of-life features: the web page (`frontend/`)

Branch `feature/quality-of-life`, not pushed. Spec: `docs/2026-12-23-quality-of-life-spec.md`. The desktop app uses the same page.

## W1: ground work (2026-12-23)
**First the tests.** `tests/playback.test.ts` runs the real playback hook against a fake server and a fake audio element and pins what
it did before the split: play, pause, steps, jumps (text, skipped block, slider, chapter), speed, voice change, both "read aloud"
switches, saving the place, start over, failed audio, media keys. Only the test's few driver functions changed with `moveTo`.
A script also drove the whole reader in Chrome at 1240, 900 and 400 px before and after: the two logs are the same, line for line.

**One way to move.** `playback.moveTo(move)`, `move` from `utils/moves.ts`: `{ kind: 'step', by: 1 }` or
`{ kind: 'jump', sentenceId | blockIndex | position }`. `ReaderScreen.move` adds the scrolling. Playback going on by itself
(`advance`) and "play to start over" are not moves, as in the spec's table.

**The playback hook, one job each**

| File in `hooks/` | Job |
|---|---|
| `useReadingPlace` | where the reader is, and moving; knows no sound |
| `clipPlayer` (not React) | the only code that changes the clip in an audio element, and when it may (since round 15) |
| `useAudioElement` | the one audio element: rate, events, play and pause |
| `useSentenceAudio` | fetches the current sentence and the next two, and puts the current one into it when it is to be heard |
| `useSavedPosition` | when the place is saved |
| `usePlayback` | joins them; holds whether the reader wants it to play |

**The ⋯ panel (P A)** has its groups: place, sound, what is read and the audiobook, ways out. "Export audiobook" is one line and opens when
pressed. It is open by itself when the book has an export, and from the export card's "Open book". `pages/ReaderPage/ReaderPanel.tsx`
fills the groups, `usePlayerPanel` holds what is open.

## W8: several PDFs at once (2026-12-23)
- **The queue** is `hooks/importQueue.ts`, plain logic without React; `useImportQueue` connects it. It lives in the app, above the
  pages, so it goes on while a book is open. Before, the import belonged to the library page and could not be seen or cancelled from a book.
- One file at a time. After a skip the next one waits until the server has let go of the skipped one.
- **What opens:** a book opens only if every file of the run was that one book and the library is on screen. So the same file dropped twice
  still opens; two different ones, or one left after a skip, don't.
- **Cancel:** "Cancel" and Escape for one file, as before. With several there are "Skip this one" and "Cancel all", and **no Escape**: one
  stray key would throw away the queue. Books that are in stay in.
- Files that fail are named together, with the texts the single card has. The message goes with the next run or when the library is left.
- Over 50 files: told while the queue runs, and again at the end with the number left out.
- A file that was moved or deleted before its turn says so (new page error `FileGone`).
- **In a book** a card says "Adding 5 PDFs · 2 of 5" with "Show"; it comes back at the end if something failed. For that the toast box moved
  from `desktop/` to `components/ToastCard`, and `ReaderPage` tells the app what is open beside the text (`onOpenPanelsChange`).
- Desktop: the first-run "Open a PDF…" takes several, too. If all are cancelled and nothing came in, the setup screen is back.
- The card no longer says that footnotes are cleaned out. No other text of the page did.

## Two fixes from the round-12 branch (2026-12-23)
Made on `feature/cleaner-order-images`, merged here.
- **Play after a failed sentence.** Cause, proven with failing tests: `play` took the message away, but nothing asked for the audio again.
  Looked at: Try again, Skip, next and previous (they load by themselves), a press on the same sentence, media keys (both were stuck, too), a voice change
  (it loads again). Now `play` asks whenever the sentence isn't loaded; a request that is under way is shared, not repeated.
- The opening card no longer says that footnotes are removed.

## W2: speed, text size, theme (2026-12-23)
- **Speed:** whole percent, 75 to 200 in steps of 5 (`utils/speed.ts`), one for all books in `lectrice.speed`. − and + around the menu of the six known
  speeds; another speed shows in the closed menu only.
- **Text size:** seven sizes in `lectrice.textSize`. Everything in the reading text is in `em` now, so it grows together; code and tables only to
  1.25 times. At the default size every measure is what it was. The sentence being read stays at its height in the window (`utils/keepPlace.ts`).
  A− and A+ in the panel and in Settings, Ctrl + / − / 0 in the desktop app only (in a browser they zoom).
- **Theme** (until 0.6.0, now a paper: `look-panel.md`): System, Light, Dark in Settings → Reading. `public/theme.js` runs in the page's head and sets `data-theme` before the first paint.
  The dark colours hang on `data-theme` only, so there is one list of them and no question about old web views.
- **Broken or old stored values** give the nearest step, or the default when they aren't a number at all.
- `hooks/storedSetting.ts` keeps a setting outside React; a change shows everywhere at once. The backup (D3) can use its `set`.
- Settings open at "Reading", the first page. The "Step back" line comes with W3.

## W4: sleep timer (2026-12-23)
- Rules in `utils/sleepTimer.ts`, wired in `hooks/useSleepTimer.ts`. Only time with sound counts. When it is up, the sentence ends, its last 3 s fade, and
  the place moves to the next sentence, paused, as on the phone. Since round 12 the last sentence is known before the time is up.
- Time is read from the clock, also at each sentence's end, so a hidden window with slow timers stops on time.
- The menu says "Stops at 23:41" while it plays, "28 min left" while paused, "Stops after this sentence" at the end.
- The moon stands beside the pill's status, not in it: that is read out whenever it changes, so a screen reader would speak every minute.
- **The full volume after a fade** (page 0.6.0). WebKitGTK gives a volume to the sound server and takes the answer for a change of its own; after several changes the answer to the last but one can come last. With the AppImage's
  libraries (WebKitGTK 2.50.4) the element kept the faded volume in 96 of 187 fades in a bare window, and the voice was silent after Play until the slider was moved. Found in the hours of random moves; also in 0.5.1 (desktop 0.3.1: 4 of 10 times).
  `loudness.ts` sets the volume again when another one comes back within a second: 0 of 48. The wrong answers came 6 to 17 ms after a change. With 2.54.5: 0 of 46 also without it. A later change is the computer's own volume control and stays.

## W3: back after a jump, step back after a pause (2026-12-23)
- **Back:** rules in `utils/jumpHistory.ts`, kept in `useReadingPlace`. The button stands above the pill; with the ⋯ panel open it is the panel's first
  line, so the slider doesn't move under the pointer. Its 10 seconds stand still under the pointer or the keyboard's focus (`useBackOffer`).
  Afterwards: Alt + ← and the first line of the chapter list, until the reader has settled. A toast goes above the button.
- **After "Back" nothing is offered** (since round 12; the spec had a way forward again): the way back always names the last place that was heard.
- In a browser Alt + ← stays "previous page" when there is nothing to go back to. In the desktop app it never leaves the book.
- **A saved place says whether it was heard** (`listened`). `useSavedPosition` compares place, `listened` and "heard since the last save", so a second pause at
  the same sentence saves its new time. The next sentence after a stop by the sleep timer counts as heard.
- **Step back:** rules in `utils/stepBack.ts`, asked by `play`, so media keys do the same. Not after a move while paused, a finished book, or a change of voice, speed or
  "read aloud". A voice sample can't come before Play inside a book: samples play on the setup screen only.

## W7: rename a book (2026-12-23)
- "⋯" on each book: "Rename…" and, on the desktop, "Remove from library…". The desktop's import menu and this one are the same `components/Menu` now, and
  `ModalDialog` moved to `components/`, because the web page renames, too.
- The server cleans the name; the page shows what comes back. A name with nothing to see in it is refused in the dialog. Typing the PDF's own name takes the own one away.
- **Where it shows:** library, window title, reader, chapter list, media controls, the question before a removal, new and unfinished exports, their cards, and the
  message that names an export using a voice model. A finished export keeps its name (spec), also in its card and in the web page's download name.
- **Import cards name files, not books:** until a PDF is read nobody knows its book. The file name is what the reader has just picked.

## W6: the page as the PDF shows it (2026-12-23)
- Opened from the page number beside the text, "See page" in the panel, and "See page" on the note of a missing picture. Nothing moves in the book, and
  playback goes on. `ViewerDialog` is the frame that enlarged pictures use, too.
- Page numbers are buttons but no Tab stops, or a book would have hundreds of them. The keyboard's way is the panel.
- ← → or Page Up / Down leaf, + − 0 change the size; enlarged, the arrows move the page and the mouse drags it. The sharper picture (`zoom`) is asked for only
  then, after the first one, and takes its place when it is there.
- After 3 seconds it says that Lectrice is busy reading a PDF. Leaving or leafing on cancels on the server. Leafing with a held key asks only for the page
  it stops at.

## W5: one panel for words, bookmarks and chapters (2026-12-23)
- One field in the rail and in the sheet. From two letters: matching chapters, then places in the text, 100 at a time with "Show more". The filter for
  chapter titles is gone; the field does that, too.
- The words are underlined in the text near the view while the list shows them. The browser draws that over the page (CSS Custom Highlight), so no block is
  drawn again. A web view that can't do it shows the list only.
- `utils/fold.ts` compares like the core's search, for chapter titles and the underlines. What is found in the text is the core's word alone.
- A place in text that isn't read aloud (a caption, code) is shown itself; playback stands at the next sentence it reads.
- **Bookmarks:** B or the panel's button. A change shows at once and is taken back if the server refuses it. A deleted one stands in the list with "Undo" for 8 seconds;
  marking the sentence again in that time brings its name back, too.
- A book without chapters has the rail as well, opened by Ctrl + F or C, for this visit only.
- `ReaderChapters` fills both panels; the name dialog is the one that renames books (`NameDialog`).

## W9: keys (2026-12-23)
- `config/shortcuts.ts` is the one table: the handlers ask it, and the "Keys" page shows it. Keys go by what is typed, so every layout works.
- The switch turns B, C, F, S and ? off, in the panels, too (`lectrice.letterKeys`; in a backup since round 12).
- The web page has no settings: "Keys…" in the ⋯ panel and "?" show the same page in a dialog. Text size and Settings keys are the desktop's.
- Chapter keys pass over sections; back first goes to the start of the chapter, as the paragraph key does with a paragraph.
- Ctrl + F pressed again in the field opens the browser's own search.

## Connections to the desktop shell (2026-12-23)
The contracts are in `lectrice-desktop`, `docs/progress/quality-of-life-desktop.md`. Nothing of this shows or runs on the plain web page.
- **Export and sleep:** while an export runs, one line says that the computer stays awake, or that it may fall asleep on battery; otherwise nothing.
- **Theme:** `window_theme` at the start and on every change.
- **Listening:** `listening_state` at once on a change, and every 20 seconds while a book plays or prepares. The switch "Keep the computer awake while listening" is in
  Settings → Reading (`lectrice.stayAwake`, on at first).
- **Opened from the file manager:** `openedFileSource` makes a queue source of each token. One file shows the library and opens its book when it is ready; cancelled, the
  book or setup screen from before is back. Several, or one more while the queue runs, leave a reader in the book, with the card.
- A damaged file and one that is no PDF both come as `PdfInvalid`; the text covers both ("may be damaged, or not really a PDF").

## Backup: the contract with the desktop shell (2026-12-23)
Written before the code, so both sides can build on it. The page never sees or sends a path and never sees the file's contents.
Dialogs open from the shell. There are no events. Errors are rejected as for every other command: `{ error: { name, code, message, … } }`.

**`backup_save({ settings })`** → `{ savedAt: string, books: number, booksLeftOut: number, waitingLeftOut: number } | null`
- Opens the save dialog with `Lectrice backup YYYY-MM-DD.json` (local date), runs `MakeBackup` and writes the file through a temp file, for the user only (0600).
- `null`: the dialog was closed. `savedAt`: UTC, as in the file. `books`: `MadeBackup.books`.
- The shell adds the app itself: `{ kind: "desktop", version }`.
- Errors: `StorageFull`, `StorageFailed`.

**`backup_open()`** → `{ token: string, summary } | null`
- Opens the file dialog (JSON files, and all files), checks the size against `MAX_BACKUP_BYTES` **before** reading, reads the file into memory and runs `InspectBackup`.
- `summary` is the core's `BackupSummary` as it is: `{ createdAt, device: "desktop" | "android" | "other", booksHere, booksMissing, booksSkipped, hasSettings }`.
- `null`: the dialog was closed. The token stands for the bytes that were read, not for the file: a file changed afterwards changes nothing.
- One backup is held at a time: a new `backup_open` that answers with a token lets go of the one before.
- Errors: `BackupInvalid` (also for one that is too large), `BackupTooNew`, `FileUnreadable`.

**`backup_restore({ token, withSettings: boolean, openBook: string | null })`** → `report`
- Runs `RestoreBackup`. `openBook` is the id of the book in the reader: its place must not change.
- `report` is the core's `RestoreReport` as it is: `{ booksUpdated, booksUnchanged, booksWaiting, booksLeftOut, booksSkipped, booksFailed, bookmarksLeftOut, openBookKeptPlace, settings: settings | null }`.
  Restored: `booksUpdated`; waiting for their PDF: `booksWaiting`; left out: `booksLeftOut` (no room for more that wait), `booksSkipped`, `booksFailed`, `bookmarksLeftOut`.
- `settings` is `null` when `withSettings` is false. The page puts them to use; the shell does nothing with them.
- Answered: the bytes are let go. Rejected: the token stays good, so the page can offer "Try again" (restoring twice is the same as once).
- An unknown token is `FileUnreadable`. Other errors: `StorageFull`, `StorageFailed`.
- It can't be cancelled from the page. Quitting cancels it (`ctx.cancellation`): each book is whole, before or after.

**`backup_discard({ token })`** → nothing. The question was cancelled: let go of the bytes. An unknown token is fine.

**`backup_waiting()`** → `number` (since round 13): how many books of restored backups wait for their PDF. The page asks at its start, after a restore and after every book that came in.

**`settings`**, the same shape in both directions; a field the page doesn't have is missing, never `null`:
`{ voiceId?: string, speedPercent?: number, readSkipped?: boolean, readFootnotes?: boolean, textSize?: number (px), theme?: "system" | "light" | "dark", stepBack?: boolean, stayAwake?: boolean, letterKeys?: boolean }`.
From a backup `theme` can also be `"black"`; the page shows it as dark and rounds the text size and speed to its own steps.
`stayAwake` and `letterKeys` came with round 12, in the core as `stay_awake` and `letter_keys`; the phone has no use for them.

**After a restore** the page reads the library, the open book's name and bookmarks, the exports and the model status again. The shell doesn't have to tell it.
**Nothing of this in the log** but counts: no titles, no file name, no path.

## D3: the Backup page (2026-12-23)
Settings → Backup, desktop only, as in F11 A. `useBackup` holds the steps, `utils/backupText.ts` every sentence, `utils/backupSettings.ts` both directions of the settings.
- **Nothing changes before "Restore".** Cancel, Escape, closing the settings and a PDF opened from the file manager all let go of the file. A file that is picked after the
  page was left is let go, too. What has begun runs to its end: Escape does nothing then, and a report nobody saw waits on the page.
- **Failures** say what happened and what to do, in the page's own words. After a failed restore the question stays for another try. Only `FileUnreadable` (the shell no longer
  has the bytes) asks for the file again. If the page was left, a toast tells it.
- **After a restore, also a failed one**, the library, the open book's name and bookmarks, the exports and the model status are read again. The open book's text and place are not.
- **Settings** are checked again in the page, although the core has done it: what makes no sense leaves the value here alone.
- "Last saved" is the page's own memory (`lectrice.backupSavedAt`), not in the backup.

**Found on the way, fixed for all dialogs** (`ModalDialog`, same rule for each):
- Escape in a dialog that was opened inside the settings closed both. React hands the `cancel` event of the inner dialog on to the outer one. Shown in Chrome before and after.
- With large letters in a narrow window the text ran under the buttons, and the settings' tabs left no room for their page. Now the text scrolls.

**Cases for all apps:** in `shared-cases/`: `speed-grid`, `sleep-timer`, `jump-history` and `step-back`, for the phone's tests, too.

## After the review: long paragraphs, and files that don't get their turn (2026-12-23)
**Marking the words of a search froze the page at a very long paragraph** (Chromium's engine, so Windows and Chrome; WebKitGTK was quick).
`foldText` asked "does it end with a space?" of a text that was still growing, and V8 answers by copying all of it, for each space. Measured with
invented text, time to fold and find: 200,000 characters 1.1 s in Chrome 154 and 1.2 s in Node before, 0.04 s now; 800,000 characters 0.12 s now.
- The text is joined once at the end. 60,000 random texts with accents, ligatures, emoji and hidden characters fold and match exactly as before.
- `utils/foundPlaces.ts`: at most 1,000 marks in a block, and none in a block over 50,000 characters. The list still has every place.
- The marks go into the `Highlight` one by one: as arguments of one call, very many of them were an error.
- Same function, looked at too: the typed words, and the chapter titles (now only their first match is searched for).

**Files opened from the file manager that won't be added go back to the shell.** The shell counts every file the page holds. Those over the limit of
50, skipped before their turn or cancelled with the rest were never given back, so after enough of them new files were turned away without a word.
- `ImportSource.letGo` is called instead of `load` when a file's turn never comes; for opened files it is `drop_opened_files`, all of one moment in one call.
- `take_opened_files` answers `{ files, leftOut }`. What the shell itself left out counts in the queue's "left out", also when nothing else came with it, and
  then a single book doesn't open over that message.
- Files dropped on the window have nothing to give back.

**The Backup page tells what is not in a backup.** The core counts it now: books that can't be read or didn't fit into the file, the same for books that wait
for their PDF, and, after a restore, books for which there is no room among those that wait. Each has a sentence of its own, only when there is one. Bookmarks left
out say "there is no room for more", because the 500 of a book are no longer the only reason.

**A book that is gone or damaged while it opens** ends in "Document not found", as before. The text now also says what helps in both cases: "Open its PDF
again to bring it back." The core repairs a damaged book that way.

## Round 12: the faults of the page (2026-12-23)
Each cause was shown with a failing test or a measurement first. "Huge book": invented, 10,724 blocks, 2.1 million characters. Times without a graphics card.

**D12-2, typing in the search field.** Not React and not the marks: WebKit lays out every block with `content-visibility: auto` again whenever a text field
changes or the focus moves. One change of the field: 355 ms with it, 0 ms without. The marks alone made no difference.
- WebKit doesn't get `content-visibility` any more (`ReadingView.module.css`); Chromium and Firefox keep it. Real key presses in WebKitGTK, until the letter is drawn:
  820 to 856 ms before, 23 to 41 ms now, with no letter waiting for the one before. Chrome: about 65 ms before, 40 ms now.
- **What it costs, in WebKit only:** the huge book opens about 0.3 s later (1.4 → 1.7 s), a step of the text size takes 0.6 s instead of 0.34 s, 20 to 40 MB more memory.
  Jumps, scrolling and every change of the focus are quicker.
- The text is not drawn again for a letter (`ReadingView` keeps its blocks), the lists may lag behind the field (`useDeferredValue`), and the marks wait for the
  answer (`answeredQuery`) and work in slices of 8 ms, only on the blocks near the view.
- **Dependent, same cause:** the Back button and a toast at the top told their height in a CSS variable on the page's root. WebKit then looked at the whole text
  again, 640 to 700 ms at a jump. Now `hooks/reservedRoom.ts` tells it to the one part that needs it.

**D12-3, the way back.** "Back" offered the place just left, and the next jump kept that as its target. "Back" now leaves nothing to go back to. The cases in
`shared-cases/jump-history.json` are corrected (two) and there are three new ones.

**D12-5, the ⋯ panel.** The ways out don't scroll any more, a running export takes a few lines (what it does is said before it starts), and the "Audiobook ready" card waits
while the panel of its book says the same. At 1200×860 nothing is hidden in any state of the export. Where something is, `ScrollBox` fades the last line under a small arrow; the dialogs and the
settings use it, too. Where hardly any line fits (under 24 lines of height) the ways out scroll with the rest.

**D12-4, damaged data.** `openProblem.ts` says it for `DocumentDamaged` (1106 here; the core decides). A core without the name says `StorageFailed`: "Try again" stays, and the text tells of the repair.

**D12-6, the current sentence.** Text above it took its real height after the scroll, or the window got another size. The view looks again whenever the text or the window
changes its size, unless the reader scrolled away. A sentence higher than the window shows its start, not its middle.

**D12-7, bookmark one line too high.** What takes no room in the line stays at the end of the line before. A word joiner keeps it with its sentence; page numbers had the same fault. On narrow windows
the mark could be left alone at the end of a line, too.

**The fade of the sleep timer** worked in WebKitGTK, but began only once the time was up. At 2× with short sentences the sentence was over before that: no fade in two of three recordings. "End of chapter" worked out its fade
before the length of the sentence was known, and then had none. Now a sentence in which the time will be up is known as the last one from its start.
`shared-cases/sleep-timer.json` has `sentenceLeft` for it. Recorded from a sound output of its own: it fades to nothing in both runs.

**Smaller:** the question before a removal names bookmarks and name (D12-8), the backup sends both switches (D12-9), Ctrl and + in the page viewer changes the page and not the text behind it (D12-11), the card
of a PDF that is read says that footnotes are kept (W11-1).

What was left here is done in the next part.

## With the core of round 12 (2026-12-23)
**Damaged books (D12-10).** The library asks `GET /api/documents/damaged` together with its list, so also after every book that came in. A quiet box above the list says: "The
saved data of “The Bird Atlas” (bird-atlas.pdf) is damaged. Add its PDF again to repair it. Your place, bookmarks and the book’s name are kept where possible."
- Several books share the line: three by name, then "and 2 more". A book of which no name can be read is "one book". A file with the name of its book isn't named twice.
- While a book is missing, an empty list doesn't say "No documents yet". If the question itself fails (an older core), only the line is missing.
- What helps is one sentence for this line and for the message in place of a damaged book (`utils/damagedBookText.ts`). `NoticeBox` and its icons moved from `desktop/` to `components/` for it.
- In the mock `?mock=damaged` shows the line, too; a file called `bird-atlas.pdf` repairs it. `DocumentDamaged` is 409 there now, as in the core.
- The test that holds the page's error names against the core's is no longer skipped.

**Books whose update can't work:** nothing to change here. The page only asks `isOutdated`, and that is false now once the tries are used up.

**Settings window (S3).** Its height was that of the page in it: 313 to 544 px at 1200×860. `ModalDialog` has the size `tabbed`, which is always as high as `wide` may get. The web page's "Keys" dialog
has no tabs and stays `wide`.

**Drop-down lists (S3)** were not the page's fault: see the desktop's note. A web view that draws them itself takes the page's `color-scheme`.

## After test round 13 (2026-12-23)
- **D13-2, several removed books.** The card held one book, and the shell deleted the one before. Now all of them can be brought back: "Removed “The Kite” and “The Lamp”" (from three on the number) with "Undo all". Another
  removal gives all of them the full 8 seconds again. The time stands still while a removal is under way, because the shell's delete takes everything that is removed. Undo for the bookmarks is another rule (one at a time) and stays.
- **D13-3, the numbers of a restore.** The core counts *every* missing book before, but afterwards only those with a place, a bookmark or a name. The page has both numbers, so the report now says the rest: "33 books had no
  place, bookmark or name to bring back". The question no longer promises that all of them continue. While the library is empty, it says how many books wait for their PDF; Settings → Backup says it always (`useWaitingBooks`).
- **D13-4, a damaged copy of the PDF.** The page viewer says that Lectrice's copy is damaged and that adding the PDF repairs it. `canTryAgain`: no "Try again" where the same request can't end differently (damaged, locked or missing
  PDF, a missing part of Lectrice).
- **D13-5, a bookmark on a full disk.** The banner showed the registry's words only, which say why and not what. `utils/notSavedText.ts` says both, and what helps. The rename dialog had the same fault.

## Waiting books: the line and "Forget" (2026-12-23)
- Settings → Backup: "3 books wait for their PDF." and **Forget**, only while some wait. The empty library keeps its longer text (`waitingBooksText`), because it has to say what helps.
- Forget asks: "The saved places, bookmarks and names of 3 books that wait for their PDF will be gone. The books in your library stay as they are." Cancel has the focus.
- It goes through `useBackup`, so nothing else of Backup runs meanwhile, a failure stands on the page ("… were not forgotten. Press Forget again."), and `onBooksChanged` has the count read again, as after a restore. A book that came in does it too.
- The question and the report take `booksWithNothing` from the core; `reportLines` no longer needs the number of the question.
- `npm test` (250), lint, build for web and desktop. Drawn in Chrome with a fake shell: the line, the question, afterwards, and a failure with one book at 500 px.

## After test round 14 (2026-12-23)
Each cause was shown first: a test that failed, or the round-14 app in a sandbox.

**D14-2, the place in a list of short sentences.** The place was written once nothing had moved for 1.5 s. Sentences of a second never let that happen: after 25 of them the file still said sentence 1. Closing the window
didn't help, because the app ends before the page is told. Now a place is written as soon as the reader is there, at most one every 0.5 s, and the next one waits until the last has arrived.
- Cost: one small write for each sentence, as for longer sentences before. A sentence that plays for minutes is written once.
- Same rule, so the same now: steps and jumps while paused. The phone always did it this way (`PositionSaver`, one a second).

**What a full disk can't keep is said once (with D14-3).** "Your place is not being saved. There isn't enough free space. Free some space, and Lectrice saves it again." It comes with the first place that is refused, not at the opening, and again only after
a place was saved in between. The refused place is tried again at the next sentence, at Pause and when the book closes. That it can be read at all is the core's part.

**D14-4, a report behind the "Audiobook ready" card.** The corner shows one card. PDFs that could not be added come before the audiobook now; that card is back when the report is dismissed. "Adding 5 PDFs" still waits behind it: it is only progress.

**D14-5, no sound output.** An error of the audio element was always called "Couldn't make audio for this sentence". Seen in WebKitGTK when the sound server ends: error 2, and the length of the clip is known. A clip that can't be read never gets that far.
So once the length is known, the message is about the sound output, without "Skip sentence".
- Found with it: the element that failed plays nothing more, and Play asked just that one. Now Play loads the sentence again.
- **Can't be noticed:** without any sound output from the start WebKitGTK plays into nothing and tells nobody. The text goes on, in silence.

**The phone's P14-5, here too:** "Chapters…", the handle of the rail, the pill's button and C show the chapters, not the results of the last search. "Find…" keeps its words.

**Labels of switches (P14-4):** every one here is a `<label>` already.

`npm test` (257), lint, build for web and desktop. What was tried in the real window stands in the desktop's note.

## N2, N3, N4, N6: the reader's buttons, the bookmark sign and notes (2026-12-24)
Spec: `docs/2026-12-24-reader-buttons-and-notes-spec.md` (on `main`), option A everywhere. The routes are in `quality-of-life-core.md`.

**N2, the strip** (`components/ReaderStrip`). "Library", "Chapters" (wide window, list closed) and the gear. `ReaderPage` draws it once for all states of the page, so the focus stays on it when the book
has opened; the open book puts "Chapters" into it. It has room of its own, so it covers nothing.
- The ⋯ panel has no footer any more: on the desktop the line "making audio for a phone" is its last one, only while it happens; on the web page "Keys…", not on touch-only devices.
- Counted on the old top of the window, so changed with it: chapter list, sheet, toast at the top, the panel's height, how high the sentence that is read may stand (`hooks/clearView.ts`), what gets the focus with Tab.
- **The web view's own Back and reload:** place, bookmarks and notes are kept. A reload still ends an import that is under way, as before.

**N3, the sign** (`components/BookmarkSign`). It stands after the block's text and not in it: an element between two words moves them by 1 to 2 px, which was measured for the old mark, too. `usePlacedSigns` measures the lines and places
all signs together before the frame is painted. In 110 sentences at 7 widths and sizes no word moved by a quarter pixel, in Chrome and WebKitGTK.
- Narrow windows keep 44 px free at the right, pictures 16. Up to three signs stand side by side in a line; more would overlap.
- No Tab stops, and a press leaves the focus where it was. Nothing is announced when the sign moves on.

**N4, notes**

| File | Job |
|---|---|
| `utils/bookmarkPress.ts` | what a press does (`shared-cases/bookmark-press.json`) |
| `hooks/useNoteCard.ts` | which card is open, when what is typed is saved, what Undo brings back |
| `hooks/leftNotes.ts` | notes that could not be saved and whose card is gone; a reload; closing the window |
| `usePlayback.waitForNote`, `goOnAfterNote` | the pause while writing (`shared-cases/note-resume.json`) |
| `components/NoteCard` | the card in the text, and the same as a dialog from the list |

- Saved 2 s after the last letter, when another window comes to the front, and with every way of closing the card. "Done", Escape and a press beside wait for the answer: if it is no, the card stays with the reason.
  A jump, another card or "Library" close at once; if the note is refused then, the book shows "Open" and the library "Save the note". These notes live as long as the app runs.
  Every letter is also kept at once in the window's session (`keepUnsaved`), not only when the page goes: a page whose process dies says no goodbye. It saves the note when it is loaded again. Until then a note typed without a rest was lost as a whole.
- **A press beside the card only closes it.** The spec left open whether the pressed sentence is read then; landing somewhere else in the book by it would be a surprise. Selecting text beside the card, to copy it, leaves it open.
- The view stands still while a card is open in the text, and goes back to the sentence that is read afterwards.
- "Note…" in the sheet closes the sheet: "Note saved · Undo" would lie under it.
- 1,000 characters: what is too much goes out of what was just typed or pasted, never from the end of the note.
- **Closing the window (desktop):** the app ends before the page is told, so the shell asks while a card is open. Contract: `note_open({ open })`; event `window-closing`; answer
  `window_close_answer({ mayClose })` within 2 s. `false` once for each text that can't be saved; the second try closes.

**N4, no note gets lost (2026-12-24, before the release).** Each case was a failing test first (`tests/notes.test.ts`).
- **A press never touches a note, whatever the page knows.** `PUT` with `note: null` only marks the sentence, and the core leaves a note that is there alone; only `""` takes one away, and
  only an emptied card and the undo of a first note send it. The answer says whether the bookmark was there: then its card opens, and there is no "Bookmarked · Undo" that would delete it. As long
  as the list hasn't come, or couldn't be loaded, a press reads it first.
- "Undo" waits for the answer to the press, and takes away only what the press made. Pressed again after "Delete" in the list, a bookmark comes back with its note and without a message.
- **"Undo" that is refused** (a full disk) keeps the note with those that wait to be saved, also from the list.
- **Typed back while a save is under way:** what is typed is compared with what was sent last, not with what has arrived.
- **Closing the window** also asks while notes wait to be saved: `note_open` is true as long as one does. They are tried once more, and the window stays open once if one is refused again. The reader shows
  those of other books, too. The shell needs no change.
- **A draft in `sessionStorage`** knows the note it was based on. When a tab is back, also after days, and the note is another one by now, the draft waits as "It was changed somewhere else meanwhile".
- Half an emoji from a broken paste is left out instead of refusing the whole note. "More" in the list is named by the first words of the note, not by all of it.
- Still so: with one book in two tabs of a browser, a note typed in one goes over the note that the other has saved since. The desktop app has one window.

**An export that waits for other speech** (`AudioExport.waitingForOtherSpeech`, after 10 s): "Waiting to start…", as for a queued one, while nothing of it is made. Later the progress stays, with "Waiting…" in place of the time left, which
doesn't pass then. Leaving a book ends its read-ahead (`useSentenceAudio`, `api.stopReadAhead`), so an export doesn't wait for a book that nobody is in.

`npm test` (310), lint, build for web and desktop.

**N6:** the core finds the words in the notes (`notes` in the answer of the search), so the page has no code of its own for it, other than the spec planned. A saved change searches again.

**Measured** in WebKitGTK without a graphics card, invented book of 2,317 pages: a letter in the note 23 to 35 ms from key to picture (the first one up to 90), also with 500 bookmarks. Opening the book 1.9 s, with 500 bookmarks, too
(6.9 s while each block was measured in turn). One sentence on: 50 to 150 ms, 35 to 100 before; the sign costs one more look at the lines.

**Checked:** `npm test` (295), lint, builds for web and desktop. In Chrome with real mouse and keys: 40 checks of what people do with card, list, panel, limits, input methods and a full disk; the strip at 9 window sizes and 200 %; high contrast.
**In the real desktop window** (debug build, core of N1, silent sink, invented PDFs): the table is in the desktop's note. A letter in a note of an 840-page book took 43 to 68 ms from key to screen.
**Not checked:** Windows, a real screen reader, a real input method (only its events), a phone line in the ⋯ panel with a real phone.

## A clip that is being opened is left alone (2026-12-24, after test round 15)
**The fault:** the window froze for good on Linux when a book was left within a second or two of its opening. The page has had it since 0.4.0 at least.

**The cause** is WebKitGTK's. While it opens a clip, the thread that reads the WAV file asks the page's thread for something and waits. If the page takes the clip away in that very moment, its thread waits for the reading one. Shown
in a page of a few lines without anything of Lectrice, in WebKitGTK 2.54.1, with the same two stacks as in the app:

| Done to a clip | While it is being opened | Once its length is known |
|---|---|---|
| taken away (`removeAttribute('src')`, `load()`) | 21 freezes in 362 tries | 0 in 192 |
| **replaced** (`src = …`) | 16 freezes in 350 tries | 0 in 60 |
| paused | 0 in 40 | |
| page reloaded | 0 in 160 | 0 in 60 |

So it wasn't only leaving a book: any step or jump could do it, too, when the clip before was still being opened. A clip takes about 35 ms for that, more when the page is busy; the large book keeps it busy just then.

**The rule** (`hooks/clipPlayer.ts`): one element for the life of the page, and its clip is changed only when it has none, or its length is known, or it has failed. What is wanted meanwhile waits, without a timer, and only the latest wish counts.
The same page with this player doing random things: 3,700 clips opened, 0 freezes. The element is silent at once. The object URL belongs to the clip in the element and lives as long, so the data isn't taken away either; the buffer keeps plain blobs now, and the special case for the last voice's buffer is gone.

**Looked at, everything that touches the element while a clip is being opened:**
- Changed the clip, so they follow the rule now: leaving a book, opening another one, removing the open one, steps, jumps, media keys, "Skip" and "Try again", the next sentence, an engine that is changed.
- **The voice sample** let go of a new element for each press; the browser could clear it away at any time. It has a player of its own.
- Only pause, or set speed or volume: pause, a note, the sleep timer, speed. A new voice or "code & tables" doesn't touch the clip that plays.
- Reloading and closing end the whole page; no page can wait there. See the desktop's note for both.
- An `error` or `ended` of a sentence that was left at that moment is no longer taken for the new one.

`tests/playback.test.ts`: eleven things that can happen while a clip is being opened, a book left and two more opened, and a clip that fails after a jump. The fake element counts each time its clip is changed too early; eight of the thirteen failed before. `tests/voiceSample.test.ts`: the sample.
The stress runs in the real window are in the desktop's note. In Chrome with the mock: 80 quick leaves and 150 quick jumps, always one element and never a clip touched too early, silent and empty after leaving; 41 ms between two sentences.
`npm test` (324), lint, build for web and desktop.

**Asked in the same report: does the page try again by itself when a sentence "couldn't be played"?** No. It pauses and says so; Play or "Try again" loads the sentence again, which works once the sound server is there.

## No clip waits in the element for its first Play (2026-12-25, version 0.5.1)
**The fault:** in the Linux files that GitHub built on Ubuntu 22.04, Play was silent for as long as a book had stood open, or since the last step: 0.3 to 8 s and more. Builds from the laptop took 0.1 s.

**The cause** is GStreamer's, before 1.24, and was measured without Lectrice. A clip that is loaded is "paused" for GStreamer until its first `play()`. The clock of its PulseAudio output should stand still meanwhile.
In 1.20.3 (Ubuntu 22.04, so the AppImage everywhere) and 1.22.0 (Debian 12) it runs. Play takes the clock's time as the clip's beginning, then the real sound starts to count from zero, and the clock stands until the
sound has caught up. In the AppImage's log: 53.6 s after the clip was loaded the clock says 53.62, and still says so 9 s after Play. In 1.24.2, 1.26.2 and 1.28.1 it says 0.

| 4 s in this state, then Play | 1.20.3, 1.22.0 | 1.24.2, 1.26.2, 1.28.1 |
|---|---|---|
| loaded, never played | **4.0 s silent** | 0.0 s |
| the same, and a seek before Play | **4.0 s** | 0.0 s |
| played and then paused, also at once after Play | 0.0 s | 0.0 s |
| loaded only at Play | 0.03 s | 0.03 s |

**The rule** (`hooks/clipPlayer.ts`, `useSentenceAudio`): the clip of a sentence is fetched as before, but goes into the element only when the reader wants to hear it, and is started in the same moment. Once something of it was
heard it may stay there, paused for any time, and Play goes on where it was.

**Play must not wait for the drawing.** Opening a clip needs the page's thread. In a book of 1,000 pages WebKitGTK 2.54 needs 100 to 300 ms to draw the page again after any change, and that came first: 0.3 to 0.6 s from the key to
the voice. So `usePlayback` knows three wishes: `pause`, `start` and `play`. With `start` the clip is being opened and the screen still shows what it showed; `play` comes when the clip is open, or after a quarter of a second.

**Looked at, everywhere a clip could stand unplayed:**
- Opened book, steps and jumps while paused, the sentence after the sleep timer, a new voice or speed before Play, a clip that comes only after a pause: followed the old rule, are put in at Play now.
- Paused before anything was heard (Play and at once Pause): put in again at Play.
- Paused in the middle, a note, another speed or an engine that was away meanwhile: the clip stays, nothing is lost or said twice.
- A step away and back: the sentence starts from its beginning, as before.
- A book that has ended, "Try again", the voice sample: they load and play at once, or play what was heard already. No change.
- The phone helper makes its speech beside the page and never touches the element.

**The end that never came** (found in the long runs for this version, the old page has it, too). Now and then the reading stood still for good at a sentence of about 0.65 s: heard to its end, no `ended`, no error. The cause is in GStreamer
1.20.3's `decodebin3`, shown with its own log and without Lectrice. One thread puts "the end" into a queue; another takes it out and sends a new beginning and the final end into the same pad. When the first thread hasn't come back yet, on a busy
computer, the pad counts as ended after that, and the final end is "Received event on EOS pad. Discarding". It needs an empty queue, so only clips that fit into the next buffer, about a second, are hit: 24 of 157 clips of 0.8 s
while three apps were working, none of 121 on a quiet laptop, and none with 1.22.0, 1.24.2 and 1.26.2 (64 to 85 busy clips each).
In the page the element then has `currentTime` = `duration`, `paused` false and even `ended` true (WebKit works that out from the position); only the event is missing.
The rule in `clipPlayer`: a clip that is played and stands at its end for a quarter to half a second is over, whoever says so. Nothing is put in again, skipped or said twice, and a slow voice, a pause or a sound server that is gone
can't look like it, because then the position isn't at the end. The console says each time that it acted.
Measured on GitHub's libraries, an invented book of very short sentences, four windows and 24 busy programs: the old page stood still 3 times in 571 sentences; the new one never in 2,637, with ten ends that the page
noticed itself. The next sentence came at most 0.6 s after the clip was over. GStreamer 1.28.1 (Fedora 44) lost no end in 470 sentences.

**The end that the rule didn't see** (page 0.6.0). The position doesn't always reach the end when the event is lost: it can stop for good a little before it. Seen first in the desktop app at 2x: a sentence was heard whole, then nothing more,
and Play pressed again three times stayed silent. In a bare window with GStreamer 1.20 and 20 busy programs clips stood 0.053 to 0.069 s before their end at 1.5x and 2x; the rule wanted 0.05.
Now a clip that is played and whose position doesn't move is over
- after 200 ms within its last 0.09 s. So much quiet the core leaves at the end of every clip (1,742 clips: one had 85 ms, all others 89.6 or more), so no word is lost;
- after 1 s within its last 0.5 s, so that a sound that only stutters keeps the end of its word. It was never needed so far.

It is looked at every 50 ms in that last half second, and before that about once a second at most. **A clip is over once,** whoever says it first: a real `ended` that comes late is passed over, also while the next clip is being opened, or a sentence would be left out.

| Bare window with this file, 20 busy programs, clips of 0.6 to 3 s | clips | stuck | saved, all within the last 0.09 s | of them the event came after all |
|---|---|---|---|---|
| 2.50.4, GStreamer 1.20, 2x | 4,451 | 0 | 4 | 1, after 115 ms |
| 1.5x | 3,625 | 0 | 2 | 0 |
| 1x | 1,025 | 0 | 4 | 1, at the same moment |
| 2.54.3, GStreamer 1.28, all three speeds | 1,765 | 0 | 2 | 2, after 87 and 122 ms |
| the file of 0.5.1 (desktop 0.3.1), 2.50.4, 1.5x and 2x | 3,901 | **1** | 0 | |

The table is for 12 clips at a time. With 6, healthy ones stood still near their end for 88 ms at most (779 clips, both versions); with 12, four needed up to 0.32 s. The player was a little too early there and lost nothing but quiet.
A lost end is still heard as a pause that is 0.5 to 0.9 s too long at that load.
**A position that stops for good more than half a second before the end** was left as it was, since nobody had seen one. It was seen on 29 December, after changes of the speed: the cause, the cure and the wider look are in `joined-page-trial.md`. Since then WebKitGTK also gets what is left of a clip as a new one
at Play after a pause.

**Two side effects.** A voice that is changed before Play is heard at once; before, the first sentence still came in the old one. And WebKitGTK now started its sound system only at the first Play, which took a second on a busy
laptop. So the player asks `canPlayType` when it is made, which starts it while the book opens, as before.

## Frontend ideas used here
- **Portal** (`createPortal`): a component draws something at another place of the page and keeps its state. The open book draws "Chapters" into the strip above it that way.
- **`ResizeObserver`:** the browser calls back when an element gets another size, after the layout and before it paints. What is placed in the callback is never seen at the wrong place.
- **`beforeunload`'s quiet brother `pagehide`:** the last moment a page has when it is reloaded or closed. An answer from the server comes too late then, so what isn't saved goes into `sessionStorage`, which only this window sees and which ends with it.
- **Deferred value** (`useDeferredValue`): React draws the urgent part first (the field) and the rest later, and gives that up when something newer comes.
- **A union with a `kind` or `phase`:** `Move` and `ImportState` are "one of these shapes". TypeScript then refuses, for example, a step
  without `by`, like a Rust enum with data.
- **State lives as high as it must live:** React throws a component's state away when it leaves the screen. The queue must survive a
  change of page, so the app holds it and passes it down.
- **Layout effect:** an effect that runs before the browser paints. It clears the old message in the same frame in which the page changes.
- **`em` and `rem`:** `1em` is the letter size of the text around it, `1rem` that of the whole page. Lengths in `em` grow with the reading text.
- **CSS Custom Highlight:** the page hands the browser places in the text ("from here to there") and a style for them; the text itself stays untouched.
- **Optimistic change:** the screen shows the result before the server has answered, and goes back if it says no.
- **CSS variable** (`--text-size`): a value on the page's root that stylesheets read. Changing it redraws the text without React doing anything.
- **`useSyncExternalStore`:** React's way to read a value that lives outside it, and to draw again when that value changes.
- **`aria-expanded`** on "Export…" tells a screen reader that the button opens something, and whether it is open now.

## For the next steps
- The backup's settings, their steps and what "black" becomes are in `utils/backupSettings.ts`; the phone needs the same table the other way round.

## Checked
- `npm test` (236, none skipped), lint, build for web and desktop.
- Screens at 1200×860, 360 px, 200 % letters, light and dark, against the approved pictures; keyboard only; a real drop from outside the page.
- The desktop screens ran in Chrome with the tests' fake shell.
- **Against the real server** (built from b59d2d0, own data folder, invented PDFs): the import queue with a scan, a torn file and a text file; skip, which left no process and no folder;
  W3, W5, W6 and W7 with a look into `meta.json`. 34 checks, all right. No word, name or title in the server's log.
  An 840-page book: the first search 0.2 s after the typing pause; a page 0.3 s, and 3.3 s while an import held the reader.
- Also in the real WebKitGTK engine (2.54, offscreen): theme from the start, size, speed, the page viewer, find with its list, the bookmark's mark.
- Backup: every step and failure with a fake shell in Chrome and in WebKitGTK, by keyboard, also while a book plays: it goes on at the same sentence with the new voice and speed.
- The sleep timer with real sound in Chrome: the volume falls over the last 3 s and is full again at the next Play.

- **In the real desktop window** (release build with the core of round 12, virtual display, silent sink, invented PDFs): damaged book, repair with place and bookmark, also with the library on the
  screen; search typing in 840 pages: 37 to 89 ms from key to screen; the ⋯ panel during an export; "Back", then nothing offered; a backup with both switches off, restored after they were on.

## Not checked
- The real desktop window (WebKitGTK, WebView2): several files in its file dialog and dropped on it, focus after a cancel.
- The window before the page's first paint, in the real desktop app.
- A real screen reader. The announcements and roles were read from the page only.
