# Quality of life, core steps C1 to C6 (2026-12-23)

Branch `feature/quality-of-life`, `backend/`. Spec: `docs/2026-12-23-quality-of-life-spec.md` (on `main`). Nothing pushed.

## N1 and N6: notes on bookmarks, and finding them (2026-12-24)
Spec: `docs/2026-12-24-reader-buttons-and-notes-spec.md` (on `main`), §4 to §6. A bookmark has a **note** now; its name is gone.

### What page, desktop and phone build on

**`GET /api/documents/{id}/bookmarks`** → `{ "items": Bookmark[] }`, in the order of the book.
```ts
interface Bookmark {
  sentenceId: number;
  createdAt: string;
  note?: string;     // not there without a note
  notedAt?: string;  // when the note was last changed; can be missing beside a note (it was a name in a test build)
}
```
**`PUT /api/documents/{id}/bookmarks/{sentenceId}`** with `{ "note": string | null }` → the `Bookmark` as it is kept.
- `note` must be there. **`null` only marks the sentence: a bookmark that is there stays as it is, with its note** (changed on 2026-12-24, before it took the
  note away). An empty note, `""`, takes the note away. Without the field, or with `name`, it is `RequestInvalid`.
- The answer is what counts, not what was typed: line breaks stay (`\n`), hidden and direction-changing characters go, spaces in a row become one, lines are
  trimmed, at most one empty line in a row, at most **1,000 characters** (code points; `[...text].length` in the page). An empty note comes back without `note`.
- `createdAt` stays when the note changes. `notedAt` only changes when the note really does, so saving the same text again is harmless.
- Undo: of a changed note, `PUT` the old text, `""` if there was none; of a removed bookmark, `PUT` with its note (it gets a new `createdAt`).
- Errors as before: `SentenceNotFound`, `DocumentNotFound`, `TooManyBookmarks` (500), `RequestInvalid`, `StorageFailed`. No new ones.

**`DELETE …/bookmarks/{sentenceId}`** as before; the note goes along.

**`POST /api/documents/{id}/search`** with `{ query, offset? }` as before; the answer has one more list:
```ts
interface SearchResults {
  total: number;         // of `items` only, as before
  items: SearchMatch[];  // in the text of the book, 100 at a time
  notes: SearchMatch[];  // in the notes, all at once: one for each bookmark whose note has the words, in the order of the book
}
```
- `notes` comes with the first page (`offset` 0) and is `[]` for later ones. `notes.length` is the number for "In your notes · 2".
- An entry looks like a place in the text: `{ sentenceId, pageIndex, before, match, after }`. `sentenceId` is that of the bookmark; the words around the match are
  the note's, on one line, with `…` where they are cut.
- The notes are looked at anew with every search, so a changed note is found at once.

**`RestoreReport.notesLeftOut`** (new, beside `bookmarksLeftOut`): notes of books that wait for their PDF for which there was no room. Their bookmarks are kept.

**The phone's FFI** (`rust/lectrice-ffi/src/book.rs`, `backup.rs`):
- `BookmarkRecord { sentence_id, created_at_epoch_s, note: Option<String>, noted_at_epoch_s: Option<i64> }`; its `Debug` must not show the note (`Bookmark`'s in the core doesn't).
- `set_bookmark(document_id, sentence_id, note: Option<String>)`, from `SetBookmarkArgs.note`. **`None` never touches a note that is there** and gives back the
  bookmark with it; `Some("")` takes the note away. The signature is the same. For the phone: an emptied note and the undo of a first note send `""` (now `NoteText.toKeep`
  and `BookmarkKeeper.setNote` make `null` of it, and the note would stay), and the test `book_services.rs` that empties a note with `None`.
- `SearchPageRecord.notes: Vec<SearchMatchRecord>`, from `SearchPage.notes`; `notes_left_out` in the record of the restore report.

**`RestoreReport.notesReplaced` and `notesNotUsed`** (new, 2026-12-24): notes that gave way because their bookmark had a different one here and in the backup. Replaced: the one here is gone,
the backup's was changed later. Not used: the backup's gave way to the one here.

**What the phone must do for the changes of 2026-12-24** (all of it compiles as it is)
1. `set_bookmark(…, None)` no longer takes a note away. Send `""` for an emptied note and for the undo of a first note. Until then an emptied note comes back with its old text.
2. "Bookmarked · Undo": when the answer to a press has a note, the bookmark was there and the phone didn't know. Open its sheet, and never delete it with "Undo". Today the list is waited for, so this is the second lock on the door.
3. An "Undo" of a deleted bookmark that is refused (a full disk) must keep the note for later, as a changed note is kept.
4. `notes_replaced` and `notes_not_used` into the FFI's restore report, with a line each. The question before a restore must not say "Nothing is deleted" any more. The page says: "Of two different notes at one bookmark, the one
   changed later is kept. Everything else that is here stays."
5. Nothing for the files: `document.next.json` is the core's own, and `delete_unfinished_at_start`, which the phone calls already, cleans up.

### How it is built
- `domain/notes.rs`: `clean_note`, joining, which note is the newer one. `domain/bookmarks.rs`: the bookmark, and what happens when two come to one sentence.
- **Stored** in `meta.json` and in backups as `note` and `notedAt`, neither without a note. `name` of the test builds of rounds 10 to 14 is read as the note, with no
  time; an object with both is a mistake: in a backup it costs its book, as every bad bookmark does, in a damaged `meta.json` only itself. The backup stays
  version 1. A test build that opens a newer library keeps the bookmarks and loses the notes at its next write.
- **Two bookmarks at one sentence** (another cleaning, or a restore): one bookmark, the older note first, an empty line between; equal notes once.
- **Restore:** of two notes at one bookmark the one surely changed later wins, else the one that is here; the other is counted. A note never goes because the other side has none.
  It is one bookmark only when its sentence says the same on both devices. When the book was cleaned in another way there, bookmarks of two sentences can come to one: then both notes stay, as after a new cleaning.
- **Books that wait for their PDF** together hold 500,000 characters of notes besides the 20,000 bookmarks. Past that the bookmark stays, its note is left out and counted.
- `Debug` of a bookmark says only how long the note is. A test logs everything (`TRACE`) while a note is set, found and refused, and looks for it.

**Different from the spec**
- **Joined notes are never cut.** The spec cut them at the limit, so a new cleaner could have thrown away what someone wrote. When both together are too long, the newer
  bookmark goes with its whole note to the nearest sentence without one. Only a book with a bookmark at every sentence has no room.
- **The core finds words in notes**, not each client by itself: one rule for spelling, for page and phone.
- **`place.json`** beside a large `meta.json`, see below. The spec would have limited all notes of a book together; that would need an error of its own on both apps and
  another way to lose a note.
- Lines are trimmed at both ends, so an indent goes. Vertical tab, form feed and U+0085 are line breaks as well (word processors write them).

**A place is saved about once a sentence**, and with it the whole `meta.json`. With 500 long notes that is half a megabyte (Latin letters) to 2.1 MB (emoji) each time,
at 5 seconds a sentence 0.4 to 1.5 GB in an hour of listening; the audio of that hour is 0.17 GB. So when `meta.json` is over 64 kB and only the
place changes, only `place.json` is written: the place, its time, and the SHA-256 of the `meta.json` it belongs to.
- Every other change writes `meta.json` whole, with the place in it, and that ends the old `place.json`: its hash fits no more, whether or not it could be deleted.
- A `place.json` that is torn, can't be read at all, or belongs to another `meta.json`, is as none. One that can't be written: `meta.json` is written whole. Then the place is the one from the last whole write, so at worst the one from when the book was last opened.
- Up to 64 kB, about 60 full notes, nothing changes on the disk. **For whoever reads the files in a test:** in a book with a large `meta.json` the place is in `place.json`.

**Measured** (release, this laptop, a book of 20,000 sentences; median of 60; a write waits for the disk). Not measured on a phone.

| Bookmarks | `meta.json` | Written whole | A place now | Written for a place | Reading it | Search in the notes |
|---|---|---|---|---|---|---|
| none | 0.2 kB | 1.8 ms | 1.9 ms | 0.2 kB | 0.0 ms | 0.1 ms |
| 50 with 60 letters | 8 kB | 2.0 ms | 2.0 ms | 8 kB | 0.0 ms | 0.2 ms |
| 500 without notes | 28 kB | 2.3 ms | 2.2 ms | 28 kB | 0.1 ms | 0.3 ms |
| 500 of 1,000 letters | 549 kB | 3.5 ms | 3.2 ms | **0.1 kB** | 0.6 ms | 1.4 ms |
| 500 of 1,000 emoji | 2,049 kB | 10.7 ms | 6.0 ms | **0.1 kB** | 2.4 ms | 14.8 ms |

- Speed was never the trouble on a quiet disk; the amount was. While builds kept the disk busy, whole writes of the last two took 260 and 800 ms.
- **Backup:** the filled room (5,000 books, 20,000 bookmarks, 500,000 Latin characters of notes, sizes as in a real library) makes 8.2 MB, under the 10 MB. With titles or notes in
  larger letters it can be more; then whole waiting books are left out of the file and counted, as before, and go on waiting here.
- **Hostile files** of 10 MB, full of tiny bookmarks, long notes, hidden characters, line breaks or one note of 5 MB: at most 15 MB more than the file, under half a second
  (test build). 4,000 damaged files with notes do no harm.

1,257 tests pass (18 ignored), clippy `-D warnings`, fmt.

## An update that is cut short (2026-12-24)
**Cause.** Places and notes stand at numbers of sentences, and those belong to one text. An update replaced `document.json` and then `meta.json`. When the app ended between the two, or the second was refused, the new text stood
there with the numbers of the old one, and because it had the newest version nothing repaired it.

**Now one write decides** (`storage/book_text.rs`):
1. The new text goes to `document.next.json`. Until 2 it doesn't count: the next start deletes it, and the next opening updates the book.
2. `meta.json` is replaced: the places in the new text, and the hash of the text that they belong to (`nextText`). From here on the update has happened.
3. `document.next.json` takes the place of `document.json`. If that doesn't work, or never comes, the text is read from where it is, and the next change of the book or the next start does it. Nothing writes over it before.

- `document.json` and `meta.json` look as before, but for `nextText`, which goes with the next change. Old libraries need nothing. **For whoever uses the files in a test:** after a kill the text can be in
  `document.next.json`. Who turns a saved book into an older one by hand must take `nextText` out of `meta.json`, too: it says that the places there belong to that text.
- An update needs room for the second copy of the text for a moment. Without it the book opens as it was.
- The folder is synced before steps 2 and 3, so the order holds when the power fails, as far as the disk tells the truth. On Windows it is NTFS's own order. Not tried with a real power cut.

**What depends on it, looked at together**
- `replace` (every update), `save` (new books, and the repair of a damaged one, which moves the places from the old text to the new), pictures that are drawn later, and what is read of a damaged book: all go through `BookText`.
- Removal, undo, places, notes and names change only `meta.json`, in one write as before; they keep the hash as long as its text waits.
- Restored places that wait for their PDF: joined into the book first and taken from the list after that, as before. Joined twice is the same as once.
- Exports of a book that was updated keep their own marks (`ExportRecord.text`), so they need no step of this.

**Tests** (`storage/interrupted_tests.rs`): the app ends, or the disk refuses, at every single change of the disk during an update (with a small and a large `meta.json`), a repair, a new book, and removal, undo and place right after an update.
With the text written first, as before, four of the six fail: a repair that was cut short left the place at another sentence.

**With the real server** (debug build, the real PDF reader, data on the disk): ten invented books, each as cleaner 20 saved it, with three sentences more at the start, 450 long notes and a place. Opening them updates all ten in 3 s. In the
middle of that the server is ended with `SIGKILL`, mostly right after a new text is written, started again, and every note is compared with the words at its sentence.

| | Kills | Notes at their sentence, before | after | Places right, after | Books caught between the two writes |
|---|---|---|---|---|---|
| now | 160 | 720,000 | **720,000** | 1,600 of 1,600 | 103 with the new text waiting and not counting yet, 7 after it counted |
| the write order before | 40 | 180,000 | 171,900 | 382 of 400 | 18, each with all its notes three sentences off, for good |

The kills left 7 half-written files behind; none was there after the next start.

**What a killed app leaves behind.** Half-written files (`.tmp…`) hold notes, too. Those in a book's folder go at the start, those of the waiting places with the next change of the list or "Forget". The server leaves files alone that are
younger than 15 minutes, because another one may use the same library.

## C5: speeds
`ExportSpeed` is a grid: 75 to 200 % in steps of 5 (26 speeds). The six old speeds are on it, so every saved export record loads as before.

**Sound**, a 40.9 s clip of `af_heart` through Sonic at all 26 speeds: length within 0.034 % of input ÷ speed; loudness within 1.2 %; share of silent
10 ms pieces 4.2 to 4.8 % (4.7 % before); the peak never above the input's; median pitch 195 to 207 Hz (198 before). The tests do the same
with an invented voice. Real M4B files at 80, 110 and 150 % are within 1 % (`export_ffmpeg`, ignored by default).

## C1: places, own names, `meta.json`
- `places.rs`: `PlaceAnchor` and how it is found; `relocate` uses it and its table gives the same answers. `text_hash` has its own file.
- `ReadingPosition.listened_at`, stamped by the core's clock when the client says `listened: true`, cleared by a plain move. A place that is
  lost takes its time along.
- `customTitle`: put over the PDF's title when a book is read (`find`, `find_shared`, summary, list), never in `document.json`.
  `RenameDocument` sits with the library use cases, because it also needs the export jobs.
- A re-clean merges name, place and time in the one locked write as before. What was saved while it ran wins, also a name that was taken away.
- Exports: an unfinished one takes the new name in its record at once, and a running one asks for the name again when its parts are joined.
- `clean_name`: one line, no control, direction or invisible characters, cut to the limit.
- `library_re_clean` checks it with a generated PDF, the real reader and library, and a raised cleaner version.

**Decisions**
- The download name of a finished export now comes from its own record, not from the book, or a rename would change it (spec §15).
- An export that is being joined at the moment of a rename counts as finished: its file already gets the old name.
- `PUT …/title` answers with the summary, so the page shows the name as it was cleaned. Leaving `title` out is an error, not a reset.

## C4: a page of the PDF as a picture
Port `PdfPageSource` → only `IsolatedPdfReader` → `Job::RenderPage` (protocol version 3 since the merge) → `draw_page`. `GetPageImage` checks book and page first.
`GET /api/documents/{id}/pages/{pageIndex}/image?size=fit|zoom`, `Cache-Control: no-store`.

**Different from the spec, and why**
- The port takes a function that opens the PDF, not the PDF: a page that waits for an import holds no file open (on Windows an open file
  would keep a removed book's folder from being deleted).
- The port takes no deadline and the job no budget. The 20 s count from the start of the worker, or a page would run out of time while it only
  waits. The worker has nothing to stop between: drawing is one call, so the watchdog ends it.
- `fit` is always 1,440 px on the longer side (`zoom` 2,400), without a width in the request: that is what the port's `max_side` and the
  12 MB of the spec (two pages) fit.
- What comes back must be a PNG or JPEG file whose own header has the size that the worker says, at most 16 MiB for a page. The same check
  now also holds for figures: it is the same rule.

**Measured** (this laptop with other builds running, release, book G: 31 MB, 1,032 pages, tagged; three tries each)

| Page | fit | zoom | Worker's peak memory, fit / zoom |
|---|---|---|---|
| 1 | 0.53–0.67 s, 756 kB | 0.85–0.97 s, 1.5 MB | 102 / 134 MB |
| 516 | 0.34–0.46 s, 283 kB | 0.50–0.65 s, 554 kB | 101 / 133 MB |
| 1032 | 0.36–0.43 s, 33 kB | 0.50–0.51 s, 61 kB | 103 / 132 MB |

An invented PDF of 192 MB (100 pages of raw pictures): 0.5–0.8 s and 0.6–1.1 s, worker up to 562 MB. The app itself stayed at 26 MB with both.
Not measured on a phone.

**While an import holds the reader** the page waits, with no file open and no worker. Its turn comes when the import's text is read, or its
pictures are drawn; between the two, while the app cleans the text, a page can be drawn. With book G the reading took 6.4 s, and
the page came half a second after it ended. Giving up while waiting took 6 ms. Drawing missing pictures in the background,
after a book was opened, holds the reader, too, for 60 s at most.

**Hostile files** (made by the local scripts, not in git): nested forms, a huge picture and packed objects end as a picture or as `PdfReadFailed`
after at most 5.6 s, the test process at 8 MB. Page boxes from 0.01 to 1,000,000,000 points stay within 2,400 px a side and 5 megapixels.
A security review is still to come (user rule).

## C2: bookmarks
`Bookmark { sentenceId, createdAt, name }` in `meta.json`; `GET …/bookmarks`, `PUT` and `DELETE …/bookmarks/{sentenceId}`. The rules are in
`domain/bookmarks.rs`: one per sentence, 500 per book, and none is ever lost when a book is cleaned again. `PlaceFinder` hashes the book once
for all of them (16 ms for book G).
- Instead of the port pair of the spec there is `find_meta` and `update_meta` (one locked write): a restore changes place, bookmarks and name
  together.
- `PUT` needs `name`, also when it is `null`: a forgotten field must not take a name away.

## C3: find a word
`domain/search.rs` folds the book once (small letters, no accents, one kind of quote, dash and space) and then only compares text.
- Counting ends at 10,000: a total of 10,000 means "9,999+". The core has no lower limit for the query; the clients ask from 2 characters.
- The page cuts nothing: `before` and `after` already have `…` where text was cut, and `match` is the book's own spelling.
- Cues ("Code example.") are not in the book and are not found.
- A search that is given up leaves what it had folded, so quick typing never starts over.
- The log used to quote a wrong JSON body. It no longer does, for all routes.

**Measured** (release, book G: 1,032 pages, 22,038 sentences, 1.7 million characters): making it ready 5 ms, each search 0.3 to 1.3 ms, also
for one letter and for the last of 10,000 matches. Not measured on a phone. Loading the text of a book that isn't open comes on top.

## C6: backup
`MakeBackup`, `InspectBackup`, `RestoreBackup` in `lectrice_app::backup`; the rules in `domain/backup.rs`; the file in `backup/file.rs`.
- The header is read first, so a newer file is called newer even when the rest looks different. Then the whole file is checked, and only then
  something is written: missing books into `waiting-places.json` in one write, each book that is here in one write of its own.
- Each book is held (`Openings`) while it is joined, so an import or a re-clean ends first. A PDF that is added during a restore finds its
  place in one way or the other.
- The time a place is judged by is `listenedAt`, else `lastOpenedAt`; nothing in the file can be later than the file, or than now.

**Different from the spec**
- A book with more than 500 bookmarks after the join keeps all that are here and takes the newest of the others. "The newest of both" would
  have deleted some that are here.
- Waiting places have a limit of their own (5,000 books, 20,000 bookmarks; those opened longest ago go), so that restoring many files can't
  fill the disk.
- The seeded test (4,000 damaged files, about a quarter of a second) replaces the fuzz target.
- No HTTP route: the shells call the use cases. They check `MAX_BACKUP_BYTES` before they load a file.

## Exports and names
An export that starts while its book is renamed can no longer keep the old name: start and rename read the name with the export registry
locked. Still so: a file that is being joined at that moment gets the old name.

## After the review: reliability (2026-12-23)
Each cause was rebuilt first with a test that failed on the old code; the same tests now pass.

**Titles and the size of a backup.** The title of a PDF goes through `book_title`: cleaned like a typed name, cut to 200 characters, else the
file's name by the same rule. Used where a book is built and where a saved one is read, so an old library shows short titles at once and its
`meta.json` is short after the next opening. A book that doesn't fit into a backup costs only itself, smaller ones after it still go in.
`MadeBackup` says what is missing: `books_left_out` (no room, or can't be read) and `waiting_left_out`.

**A removed book that is being cleaned again.** `Openings` gives each caller a cancellation of its own, a child of the request's:
- Removing cancels the update of that one book. The opening then ends with `DocumentNotFound`; undo brings back the old text, and the next
  opening updates it. A backup that holds the book, or whatever else the caller does, is not cancelled.
- The purge waits for its turn with the book, looks again whether it is still removed, and only then deletes. A book that came back stays.
- `replace` fails with `DocumentNotFound` when the book is gone, under the lock that `delete` holds. A new import (`save`) still makes the folder.

**Reading a backup.** Place and bookmark write out the four fields of their anchor instead of flattening it. The file is the same. The
largest file takes less than 40 MB to look at, whatever is in it (450 MB before).

**Places that wait for their PDF.**
- What waits already never makes room for something new. New books come in while there is room (5,000), the last opened first; their
  bookmarks as far as there is room (20,000). `RestoreReport` counts both: `books_left_out` (new) and `bookmarks_left_out`. `books_waiting` is what
  really waits.
- `RestoredPlaces` (`documents/waiting.rs`) joins them with a book that is here: on undo, when the PDF of a removed book is added again, and at
  the start, where they used to be deleted. A paused export takes a name along each time.
- `CountWaitingPlaces` and `ForgetWaitingPlaces` for a screen, if there will be one. Forgetting also deletes a list that was put aside.
- A list that can't be read is logged and kept as `waiting-places.damaged.json` before a new one is written.

**Searching a book that is one long sentence.** One walk over the sentence finds the places of all results; before, it was two for each
result, from the start. 17 million accented letters: 0.7 s for a search with 100 results (release build on this laptop). Folding and walking look every 64 kB whether the search was given up. A search takes the folded book out of the
memory while it works, so removing a book waits for no search, and a book removed meanwhile is not remembered.

**One damaged file.** A `meta.json` that can't be read costs only its book: list, imports, backup, storage page and start go on. It is
logged once by its id, and nothing of it is deleted. **What the person sees:** the book is missing in the library, and a backup says that
one book was left out. **Adding its PDF again repairs it:** the book is made again, with what can still be read of its place, bookmarks and
name, up to the place where the file breaks off (`storage/salvage.rs`); if that is nothing, it starts as a new book. The damaged `meta.json` is
kept beside it as `meta.damaged.json`, one copy at most; a damaged `document.json` is not, the PDF gives it back. With the old text at hand the places
move to their text, else by number. A cancelled or failed repair changes nothing. A file that the disk can't read at all is no damage in this
sense and stays an error: it may be readable the next moment. An export record that can't be read is left out, too; before, the app
did not start. The log names the place of a mistake in a file, not what is there.

**Places written while a book is cleaned again.** The number of a sentence belongs to one cleaning. Saving a place, setting and deleting a
bookmark now check inside the locked write that the book is still the same cleaning (`update_meta_of`), and else look the sentence up by its text.

**A page of a removed book.** When its turn comes, a page looks again whether the book is still in the library.

**Turns with the PDF reader** come in the order of asking (`Turns` in `lectrice-infra`), also in process. Before, whoever just had one could take the
next one, too.

**Names** that only hold signs without a shape are refused, blank signs count as spaces.

**New in public types:** `MadeBackup.books_left_out`, `MadeBackup.waiting_left_out`, `RestoreReport.books_left_out`
(`booksLeftOut`), `DocumentReader::list_damaged` and `find_damaged` (have defaults), `Cancellation::child`, `book_title`; `add_waiting` returns `WaitingLeftOut`;
`WaitingPlaces::forget_all`, `DocumentWriter::update_meta_of`, `LibraryServices::count_waiting` and `forget_waiting`. Gone: `DocumentWriter::save_position` and
`ReadingPosition` (`SaveReadingPosition` is as it was). `ImportPdf` takes `RestoredPlaces`, `DocumentDeps` no waiting list. `RemoveDocument`, `RestoreDocument` and
`PurgeRemovedDocuments` take more when they are made, which only `assemble` does.

**Still open**
- A restore can't be undone: a newer place in the file replaces the one that was here.
- The text beside the backup button should also name the PDFs' file names and the names of bookmarks: both are in the file.
- A search holds the folded text of one book: as large as the text, up to four times for signs that stand for several letters.

## Gates
After C1 (with C5): 988 tests pass. After C4: 1,010 tests pass, 17 ignored (they need the books, ffmpeg or local files). `clippy -D warnings` and
`fmt` are clean each time.

After C2 1,020, after C3 1,037, after C6 1,055, after the review 1,083, with the fix line merged in 1,102, after the repair of
damaged books 1,111, after test round 12 1,178 tests pass (18 ignored).

**One target folder for two worktrees mixes their crates.** Cargo names the crates of a workspace by their path inside it, so two worktrees write the
same files, and it only compares dates: a worktree whose sources are older than the last build of the other gets that build as its own
(`Fresh`). Shown with two copies of the core. The tests above ran with crates of their own: `--config
profile.dev.package.<crate>.codegen-units=17` (and `profile.test`) for the six crates gives them other file names, and the outside crates stay shared. Each worktree needs a number of its own.

## After test round 12 (2026-12-23)
Each cause was shown on the code before, or with its rule put back: the new tests for places, exports, waiting, failed updates and damaged copies fail
with it.

**A place on words that the book repeats (D12-1).** The rule was "the same words, nearest page". When the words of the place had become part of
another sentence, the nearest was their double, however far. What stands on a page of the PDF stays on that page in every cleaning, so now:
1. The same words on the page (or across its edge, for its first and last sentence), and of several the one with the same sentence right before
   or after it, then the one with as many like it before it. It counts only with such a neighbour, or when the page says the words as often as before.
2. Else what follows the sentence that was before the place, or what is before the one that followed it.
3. Else the sentence that has the letters which stood there, counted from the start of the page.
4. A page without text now: the nearest text before or after it.

A backup holds what this needs beside each place (`around`: two hashes and three numbers). Without it, as in older files, the page and the number
have to do. Headings are not looked at: the page of the PDF says more. Reading place, bookmarks, a repair, undo and restored places all go
through `PlaceFinder`.

Every sentence of saved books taken as a place, old cleaning against version 17:

| Book G saved by | Sentences | More than a page away, before | now | Order turned around, before | now | Words gone: the place is in the sentence that has them now, before | now |
|---|---|---|---|---|---|---|---|
| version 16 | 22,038 | 4 (897 pages) | **0** | 294 | 7 | 14 of 90 | 38 of 90 |
| version 14 | 21,516 | 17 (897 pages) | **0** | 645 | 14 | 77 of 519 | 348 of 519 |
| version 9 | 21,766 | 58 (880 pages) | **0** | 851 | 40 | 251 of 847 | 432 of 847 |

The place on p. 349 of the report stays on p. 349. 900 equal answers in one invented book, a tenth of the questions left out and a seventh joined with
their answers, all go to their own. 500 places cost 0.6 ms in book G after 33 ms for both texts; among 100,000 equal sentences on one page 0.6 s.
Where a footnote moved behind its paragraph, a place in it can land at the foot of the same page.

**Exports in progress** used the numbers of the old text: they failed with `Internal`, or, with as many sentences as before, joined parts of two
texts. `ExportRecord.text` says which text it is. The range follows by the rule above. Finished parts stay when the book still says exactly what is in
them (their marks get the new numbers), else the export starts again. An unfinished part of a book in a record of an older version can't be found
again and fails as before.

**Damaged data (D12-4, D12-10).** `DocumentDamaged` (1106, 409) for a file that can't be understood or is gone, `StorageFailed` for a disk that
fails; only the first is repaired by adding the PDF. A book whose `meta.json` is damaged is in no list; `GET /api/documents/damaged` names it, with its
own name, the PDF's title or nothing, as far as `meta.json` up to its break or `document.json` say it, and with the name of its file. For the page: ask
once when the library is shown, and say which PDF to add ("The Bird Atlas can't be read. Add bird-atlas.pdf again to repair it", without a name "One
book…"). It is gone from the answer as soon as it is repaired. Such a book can't be removed yet.

**Updates that can't work** are remembered (`failedUpdate` in `meta.json`) for the cleaner version: one try for what the PDF says of itself or a limit,
three for a reader that died, none are counted for memory, a missing reader or the disk. Adding the PDF forgets it and compares the saved copy byte for byte.

**What an import costs after the PDF is read.** `import_growth` cleans, splits and saves 46 invented documents, each once and twice as long: 12
that go on over all pages (a listing, a paragraph without an end with notes, pictures, citations or open quotes, headings, bookmarks, chapters, a
table) and every layout of `cleaning_growth`. Twice the length may take 2.4 times the work; now it takes 1.9 to 2.2 times. On the code before, seven fail:

| Document | Before, once and twice as long | Now |
|---|---|---|
| headings named like lists of references | 3.0 s, 11.1 s | 0.6 s, 1.2 s |
| citations in every sentence | 0.8 s, 2.8 s | 0.2 s, 0.3 s |
| one listing | 1.5 s, 5.0 s | 0.6 s, 1.1 s |
| a listing of numbered lines | 0.3 s, 0.8 s | 0.2 s, 0.4 s |
| notes and pictures beside a paragraph | 4.4 s, 10.6 s | 3.2 s, 6.6 s |
| bookmarks that all name the same | 0.9 s, 2.6 s | 0.5 s, 1.1 s |
| bookmarks to pages without headings | 0.8 s, 2.1 s | 0.6 s, 1.3 s |

Quotes that never close failed in one of two runs; that document is twice as long now. The names of headings and the search for a chapter's first
sentence grew the same way and were changed too. With the real worker: a PDF of 1.2 kB took 87 s and now 0.9 s; cancelled after 1.5 s it came back
after 82 s before, and a longer one now after 0.07 s, with nothing left on the disk. A log of 160,000 lines is cleaned in 1.1 s instead of 22.9 s.

**Memory.** `import_memory` compares `cleaning_bytes` with the real peak: a million sentences of two letters 91 MB (said 177), 200,000 texts of
a letter 218 MB (said 410), 20,000 labels and bookmarks 14 MB (said 90). A PDF of 2 kB that took 1.2 GB and left hundreds of megabytes is
refused as `PdfTooComplex`; the largest document of such sentences that is accepted takes 230 MB.

**No harm.** Text, pictures' names and contents of the seven books and 559 other test PDFs are byte for byte the same as before; no label or bookmark
of them was long enough to be cut. Book G in turn with the code before, three times each: 8.46 to 8.48 s before, 8.44 to 8.47 s now.

**For the shells, new since the review:** the registry name `DocumentDamaged` 1106; `isOutdated` instead of comparing cleaner versions; the
fields `DocumentMeta.failed_update`, `ExportRecord.text`, `NewExport.text`, `BackupSettings.stay_awake` and `letter_keys`; `DocumentReader::list_damaged`
returns `DamagedBook`; `DocumentWriter::mend_original_pdf`; `build_toc` takes `WorkLimits`. `PdfTextSource` and `PdfFigureSource` are as they were.

## Waiting books, after test round 13 (2026-12-23)
**`InspectBackup` counts as `RestoreBackup` does.** It took every book that isn't here for one that would wait; the restore counts only those with a place, a bookmark or a name. A test with one of each kind failed before.
- `books_missing` is now what the report calls `books_waiting` and, without room, `books_left_out`. The rest is `books_with_nothing`, in the summary and in the report: 3 missing and 33 with nothing, before and after.
- Depends on it: the texts of the page and the phone, which had worked the 33 out themselves (and not at all when a book had failed). Both take the number now.
- Still only told afterwards: books that find no room among 5,000 waiting ones, because that needs the join itself.

## Before the release (2026-12-23)
- **A backup made again and again** (`MakeBackupArgs.previous`): the phone makes one each time the app is left, and each one read the text of every book with a place. With the file made before at hand a book's text is only read when it has a
  place or a bookmark that isn't in there: the same sentence of the same cleaning has the same anchor. The new file is the same, byte for byte (test). A file that can't be read costs only the time it would have saved.
- **A picture that was cut off** (a full disk, a damaged one) is written again when the book is; before, any file with its name counted. Only the length is compared: the name is the hash of the contents.
- **The damaged books in the library's list:** `document.json` is only read when `meta.json` doesn't say both names.

**Left as it is**
- An update that ran out of its five minutes counts as one that can't work, like a limit of the PDF. To count it as one try of three, the clock needs an error of its own, and both apps show errors by name. Adding the PDF again helps.
- The file name of an exported part doesn't say which cleaning it is of. After an update another part could get the same name, if both ends have the same numbers.

## After test round 14 (2026-12-23)
**D14-3, a full disk kept a book of the library shut.** Opening writes the time into `meta.json`, for the order of the list, and an error there ended the opening. Now it is only logged (`opens_without_room`). Two tests failed before: opening from the
library, and opening the same PDF again; each also with a newer cleaner, whose update can't be saved either: the book opens as it is.
- Same rule: `ImportPdf` forgets a failed update before it tries again. That write may fail, too.
- Another rule, untouched: a removed book that is added again must be written, or it would be gone at the next start. Places, bookmarks and names say themselves that they weren't saved.
- Tried in the desktop window with the library on 8 MB of its own, filled to the last byte: the round-14 app said "This book could not be opened", now it opens and reads.
- Only `StorageFailed` (a full disk has that name, too) is let through. A damaged book or one that is gone still says so.

1,215 tests pass (18 ignored), clippy `-D warnings`, fmt.

## After the Windows test: the export that waited for other books (2026-12-24)
**What the log says.** Two books were opened and left, then a third one was opened and exported 25 s later. The export was made 156 s after it was started, and at 5 % it said 3,909 s where 150 were needed. Three causes, each shown
with a test on the old code:
1. **Read-ahead outlived its book.** Up to four plans were kept, and their jobs were made in the order they were asked for: the oldest book first. That also held up the read-ahead of the book that was open.
2. **An export's own sentences stood last.** Its book had been read ahead, so the export asked for sentences that were queued already, and such a job kept the higher of the two priorities. Which one goes first changes, though: a minute
   after the last sentence the listener asked for, exports go before read-ahead. From then on the export's sentences were read-ahead, behind 186 of another book.
3. **The wait counted as work.** The rate was the time between two finished sentences.

**The rule now.** What the listener waits for; the read-ahead of the book they are in; exports; and when nobody has listened for a minute, exports before the read-ahead. As before, but:
- `ReadAhead` has one plan, as there is one listener (`HelperFill` always had one). Going on in another book or voice drops the plan before. Coming back plans again, and what was made is in the cache.
- A job stands in the queue of each priority that somebody asked for (`SpeechWorker`), so it is made as early as if each had asked alone.
- `CancelHandle::began` says when the engine began with a job, and only from then on time counts for the export (`exports/progress.rs`, `time_spent`).
- An export that other speech has kept waiting for 10 s says so: `AudioExport.waiting_for_other_speech`. A slow phone takes seconds for a sentence, so taking turns is no waiting. It isn't read back from a saved record.

**What depends on it.**
- Prepare asks at the priority of exports and had the second fault, too: fixed with it. It has no time left. Prepare and an export take turns, as `14-prepare-mode.md` says.
- The helper: `pause_for_helper` now also drops what this machine still had to make for the book before. A computer that helps a phone makes the phone's sentences before its own exports, as decided (`24-desktop-helper.md`); such a wait counts as one, too.
- Several exports: one at a time, in the order they were started, and the others are `queued`. Nothing to change.
- The phone's shell already stopped the read-ahead of a book that is left; the desktop never did.
- The log names the queue a sentence came from. It said "Export" for read-ahead in the idle minute, which hid the second cause.

**Leaving a book for the library** ends its read-ahead at once (2026-12-24): the core can't tell that a book was closed when no other one is opened, so the page says it with
`DELETE /api/documents/{id}/read-ahead`, as the phone's shell does with `stop_read_ahead`. Only when a tab of the browser page is closed without that does an export still wait for up to a minute.

**While nobody listens the read-ahead rests** (2026-12-25). It only gave way to exports before, and went on until the 10 minutes were made: after a pause, with the window minimised, after a book was opened without Play, for a tab that was closed, and for a page whose
process had died (4.4 times as fast as speech: up to 2.5 minutes of full load, twice that at speed 2). Now nothing more is made ahead when no sentence was asked for within a minute (`LISTENER_IDLE_AFTER`), and what is queued goes on with the next one.
- A reader asks at every sentence, so listening never comes near the minute. One sentence that is heard for longer than that only makes the read-ahead rest until it ends.
- Exports and "Prepare" ask at a priority of their own and go on. So does a phone's audio at the gate, which the read-ahead no longer asks for its turn meanwhile.
- The phone's shell stops the read-ahead itself, at once when the app is left (`docs/android-logic/08-read-ahead-and-cache.md`); it doesn't need this.
- Looked at on the desktop and fine: a book left for the library ends its read-ahead at once, closing the window ends the app, "stay awake" ends 90 s after a page that says nothing, and a phone that is gone is noticed after 15 s, with its queue.

## For the shells
- After the Windows test: `AudioExport.waiting_for_other_speech` (`waitingForOtherSpeech`) is new. The page shows "Waiting to start…" for it, and beside the progress "Waiting…" instead of the time left once
  something is done. Phone: the record of the FFI needs the
  field, for the text `export_waiting_engine`. Without it nothing breaks: the export shows how many sentences are done, and no time left before the first.
- `Adapters`: `page_source`, `waiting_places`. `SaveReadingPositionArgs.listened`. New fields in `DocumentMeta` and `DocumentSummary`.
- The mirrors of the error registry need `PageNotFound` 1104, `TooManyBookmarks` 1105, `BackupInvalid` 4101 and `BackupTooNew` 4102.
- A phone short of memory calls `DocumentServices::release_memory`.
- `RestoreReport.books_left_out` and the two counts of `MadeBackup` want a line on the Backup page. `bookmarks_left_out` now also counts bookmarks
  for which there is no room among the waiting places, so "a book keeps at most 500" is not always the reason.
