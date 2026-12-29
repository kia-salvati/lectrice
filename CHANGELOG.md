# Changelog

> Versions were renumbered to 0.x while Lectrice is in beta (2026-10-24): `1.0.0` is now `0.1.0` and `1.1.0` is
> now `0.2.0` (tags `v0.1.0`, `v0.2.0`).

All notable changes to Lectrice are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The version in `backend/Cargo.toml`
(`[workspace.package]`) equals the release tag.

"Core" is the shared Rust library (`lectrice-domain`, `lectrice-app`, `lectrice-infra`, `lectrice-link`) that the
Android and desktop apps pull by tag. While in beta (0.x), a change to a core trait, public type or saved format raises the minor version.

## [Unreleased]

## [0.6.0] - 2026-12-30

Contract for the apps: `docs/2026-12-25-core-0.6-contract.md`.

### Added
- **The voice goes on wherever you go:** in the library, in the settings, while you look at another book, and through another voice model. A small player shows what is read, and its name leads back.
  Another book is only looked at while you listen to one; "Listen to …" or a press on a sentence changes over.
  Before the book you listen to is removed, the question says that the voice stops reading it.
- The system's media controls show the chapter, too.
- **One sentence that can't be read no longer stops the voice (page).** It is tried once more, then left out with a message; the third in a row stops. A voice that isn't in the model gives way to the default one.
- **"Aa": how the page looks (page).** A panel in the reader and the same choices in Settings → Reading: three ready pages, the text size in percent, seven papers, and letters, lines, spacing and width one by one. A press shows at once in the book, and the line
  that is read stays in view. "Quiet the other paragraphs" makes all but the paragraph that is read paler in the book you listen to; it is off at first.
- The sleep timer goes on into the next book. Space plays and pauses on every screen where the player is seen. A PDF that is added while a book is read opens nothing; one from the file manager is shown at once.
- **The reading goes on by itself after an end of the page's process (desktop).** On a very busy Linux computer the system can end the part of the program that draws the page. The page came back, but the voice stayed silent until Play. Now it goes on after about two seconds with the same
  sentence, and a sleep timer keeps the time that was left. What was paused stays paused, and if it happens again and again the page waits for Play.
- `shared-cases/`: `audio-errors.json`, `short-title.json`, and another book in `sleep-timer.json`.
- **Natural pauses.** A setting with three steps: Short sounds as before; Natural and Long wait longer after a sentence, a paragraph and a title, and cut less of the commas. A book gets about 10 to 14 % longer with Natural, 18 to 24 % with Long. The same rule holds
  for listening, for audiobooks and with a helper computer, and nothing that is in the cache has to be spoken again. A client that doesn't ask for pauses gets Short.
  "Hear it" lets you hear the choice, and says "Preparing audio…" while its sentences are made.
- Every book in the library says how much of it is left and whether it is finished, for every setting of "read aloud". The numbers stand in `length.json` beside the book; a book of an older version is counted the
  first time its summary is asked for.
- `POST /api/documents/find`: books by name or file name, compared as the search in a book does.
- The sound of a sentence and a voice sample can be cancelled by their request id, as imports and searches can.
- Backups can hold how the page looks, the pauses, and which corrections are switched off. The version of the format stays 1; older versions ignore the new fields.
- A finished audiobook says how many sentences the voice couldn't read.
- **"Words from Lectrice": common short forms and numbers are read as people say them.** "Henry VIII" is "Henry the Eighth", "$3.5 million" is "3.5 million dollars", and "Dr. Smith" is "Doctor Smith" without a stop after the dot. The nine entries are a list
  that can be shown, each with a plain name and examples, and each can be switched off (`GET /api/corrections`, `PUT /api/corrections/{id}`). The text on the page stays as it is. Only the clips of sentences that are read differently are made anew; an
  audiobook that isn't finished keeps the words it was started with, and a helper computer needs no update.
- The spoken text is a step of its own, which knows for every spoken word where it stands in the shown sentence.

### Changed
- **For apps that build on the core:** new fields in `SpeakSentenceArgs`, `SpokenSentence`, `StartAudioExportArgs`, `EstimateAudioExportArgs`, `AudioExport` and `DocumentSummary`; `SpeakVoiceSample` takes `VoiceSampleArgs`;
  `RestoreBackupArgs.open_book` is the list `open_books`; `DocumentReader::list_named` and `DocumentWriter::save_length` are new.
  Shells hand in `Adapters.corrections` (`FsCorrectionStore`); `AudioKey` has the field `correction`, and the error `CorrectionNotFound` is new.
- The clips of the voice are neutral: cut edges, and commas as the voice makes them. Engine ids, revision and the names of clips are the same, so clips of older versions still fit, also between a phone and a computer.
- The speech library can be left out of `lectrice-infra` and `lectrice-api` (feature `kokoro`); `kokoro_facts` has what is known without it.
- serde 1.0.230; 1.0.229 was withdrawn. serde_json 1.0.157 and snow 0.10.2, which bring security fixes; Lectrice wasn't open to those faults. With snow come newer versions of its cryptography. The link between phone and computer is the same.

### Fixed
- **Reading could stop without a word after a change of the speed (desktop on Linux: the AppImage, Ubuntu 22.04 and Debian 12; 0.3.1 has it, too).** The player said that it played, nothing was heard, and Play didn't help. An older version of PulseAudio's
  library can lose the time when a sound is stopped and started again, and a change of the speed does that. Now the rest of the sentence is played as a new sound. You may hear a gap of about a tenth of a second when the speed changes, and the voice
  follows a moment after the last of several presses. No word is lost or said twice.
- **The page notices by itself when the sound has stopped (page).** After three seconds the sentence goes on from there. If that doesn't help three times in a row, the page says that the computer can't play sound. In a minimized window the end of
  a sentence that the sound system lost is noticed after two to three seconds.
- **"Preparing audio…" for a long time after many quick jumps (desktop).** Sentences that nobody waits for any more leave the queue.
- **A PDF dropped on the window was not added (desktop on Linux).** WebKitGTK gives no page the dropped files any more since its safety fix of CVE-2025-13947. The page now asks the shell for them (`take_dropped_files`); browsers and
  Windows work as before. It takes them wherever they are let go, also when the last movement of the hand led into another part of the page.
- **The sentence that is read could be missing from the screen (page, on Windows and in browsers).** It happened with large letters or a low window, when a sentence higher than the window stood far down in a long paragraph. The browser only
  guesses the place of such a sentence until the paragraph comes near; now the paragraph is laid out first.
- A typed note is no longer lost when the part of the program that draws the page ends while the note is written or saved (page). It is kept until its save was answered, and saved after the page is back.
- The panel of a book that was read to its end says "Finished" and no longer "under a minute left" (page).
- Closing the chapters with Esc in a book that is only looked at no longer moves the text (page).
- When the text of the heard book was made again, its old place was saved over the moved one (page).
- Another book that was opened in the first tenth of a second after Play took over, and the first one fell silent (page).
- **The voice fell silent for a second or two while a very long book was opened or got other letters, a theme or another width (Linux).** The page did that in one go; now it does what is in view at once and the rest
  in short pieces. Such a book is also there sooner, and its lines stay where they are meanwhile.
- **An export kept nothing when the voice failed.** One sentence that ended with an error made it fail and deleted its finished parts. Now that sentence is left out; three in a row pause the export, and so does a voice
  that is gone. "Prepare this chapter" goes on after such a sentence, too.
- **A sentence asked for without planning ahead never reached the helper computer.** The phone waited for it up to three seconds and then made it itself. The same wait came before a sentence that the computer had refused; now the phone makes that one
  at once.
- **A computer made some sentences twice for a phone.** When the phone needed the sentence that was just being made, or planned anew after a jump, the computer started it once more. At the start of a book that was nearly half of the work. Now the
  sentence is made once and its one clip answers both requests. This helps phones that already have Lectrice, too.
- **A fast computer stopped helping a phone after 240 sentences.** It refused all others of that minute, and the phone never asked for them again. Now the limit only counts while the computer has speech of its own to make, for listening or an audiobook, and then the phone's
  sentences wait instead of being refused. Phones that already have Lectrice get their whole 30 minutes, too.
- The library knows that a book is finished also when it ends in a listing or a table and those are read aloud, and it no longer calls a book finished while the listener is still in the footnotes, captions or skipped pages at its end.
- **A very long sentence of a phone no longer keeps everybody at the computer waiting.** The computer speaks sentences of up to about 1,500 characters for a phone, so many as the slowest voice says in the two minutes that a clip may be long; a longer one the
  phone speaks itself, as it already did when the clip got too long. And while the computer reads aloud or makes an audiobook itself, a phone gets at most half of the voice's time. Phones that already have Lectrice understand this, too. Of the 47,000
  sentences of six test books three are longer, all in listings that are read only on request.
- **A sentence that the computer refuses is made ahead by the phone.** Before, nobody made it until the listener got there and waited in silence, on a slow phone for minutes. Who jumps to such a sentence hears the phone's voice at once, and a
  sentence that the computer only had no time for is asked for again.
- **A phone on a weak network that comes back leaves no old connections behind on the computer.** They held memory until all that waited for the phone was sent. "Forget" and a change of the voice model now reach a phone at once, too, also when much is
  waiting for it.
- **A phone that came back was shown as gone.** The computer heard of the end of the old connection only afterwards and took it for the phone's. It could then go to sleep while it made speech for that phone.
- A phone that sends far too much is slowed down by the computer, and what phones do can't fill its log any more.
- When the voice breaks down at one sentence of a phone, only that sentence fails. Before, the computer helped no phone any more until it was started again.
- A backup of a very full library can always be read again, also when it holds long settings that came from another device.

## [0.5.1] - 2026-12-25

A small version for Lectrice for desktop 0.3.0 and Lectrice for Android 0.2.0. Nothing changes for apps that build on the core, and saved books stay as they are.

### Fixed
- **Silence after Play on Linux.** After opening a book or going to another sentence, Play was silent for as long as you had waited before it, in the AppImage and on Ubuntu 22.04 and Debian 12.
  An older version of the sound library GStreamer lets its clock run while a loaded sentence waits. The page now loads a sentence only when it is to be heard.
- **Reading stopped by itself after a very short sentence,** now and then on a busy computer, with the GStreamer of Ubuntu 22.04, so in the AppImage, too. It loses the end of a clip that is shorter than about a second. The
  page now notices by itself that a clip is over.
- **Speech was made ahead although nobody listened:** after a pause, with the window minimised, after the page was closed, and after a book was only opened, until the next 10 minutes were made. The
  read-ahead now rests a minute after the last sentence that was asked for, and goes on with the next one. Exports, "Prepare this chapter" and the speech for a phone go on as before.
- A voice that is changed before Play is heard from that sentence on. Before, the first sentence still came in the old voice.

### Changed
- Vite 8.3.7, which fixes a critical flaw of its development server (GHSA-p4f5-76q4-ffq7). The finished page never had it.

## [0.5.0] - 2026-12-24

PDFs come out in the order you would read them, with their pictures, and there are many small comforts for reading and listening. The apps
that use this version are Lectrice for desktop 0.3.0 and Lectrice for Android 0.2.0.

### Cleaning a PDF

#### Added
- **Pictures stay.** Every figure, diagram and photo is shown at its place in the text, next to its caption. They are never spoken.
- **Footnotes stay,** as small notes after the paragraph that has their mark. "Read footnotes aloud" decides whether they are spoken; it is
  off at first.
- A PDF without a table of contents of its own gets its chapters from its page headers.
- Powers and indexes are read in words.
- Reading a PDF, or updating a book, can be cancelled. Nothing is left behind.

#### Changed
- **Reading order.** Columns are read one after the other and text from top to bottom, however the PDF was made. Paragraphs, lists and
  sentences go on over the end of a page and past a picture, table, listing or box.
- **Saved books are cleaned again once,** the first time you open them. Your place and your bookmarks move with their sentences.
- Reference lists, citation marks such as `[12]`, watermarks and sideways text in the margin are taken out.
- Long tagged PDFs, as word processors make them, open much faster: a book of 1,000 pages in about 8 seconds instead of 20.

#### Fixed
- **Missing letters:** words such as "office" came out as "o ce" in some PDFs. A sign that can't be named is shown as `�` and not spoken.
- Tables, listings, note boxes, captions and lists are recognised far more often, also over two pages, and no longer mix with the text beside them.
- Ordinary lines at the top or bottom of a page were taken for page headers and left out.
- Words that ran together, were cut in two at a line end, or stood letter by letter on turned pages.
- A PDF with a few stray bytes before its beginning is accepted.

### Reading and listening (web page and desktop)

#### Added
- **Find:** one panel for words in the book, bookmarks and chapters.
- **Bookmarks** on a sentence, with a note if you like, up to 500 for each book.
- **See the original page:** press a page number to see that page as the PDF shows it.
- **Back to p. N** after a jump, and a step back of one or two sentences after a long pause.
- **Sleep timer:** stops at the end of a sentence, or at the end of the chapter, with a fade.
- **Speeds from 0.75× to 2× in steps of 0.05.** The speed and the voice picked last are used for every book, also after a restart.
- Text size, and a light, dark or system theme. Desktop: seven sizes, the largest twice the normal one.
- More keys, all listed in the settings. Keys of a single letter can be switched off.
- Pictures open larger on a click.

#### Fixed
- The place is saved at every sentence, however short.
- A change of voice, or of what is read aloud, no longer stops the sound.
- The window froze when a book was left, or a sentence skipped, while its sound was just being opened (WebKitGTK, so the desktop app on Linux).
- A sound output that stops working is named as the reason.
- Space plays or pauses also after a click on a player button.

### Library, backup and export

#### Added
- **Backup:** places, bookmarks with their notes, book names and settings in one file, also between phone and computer. It holds no PDFs and no text of books,
  but it shows which books you read and what you noted. What belongs to a PDF that isn't here waits until you add it.
- Several PDFs at once, up to 50, one after the other.
- Rename a book, or go back to the PDF's own name.
- Desktop: remove books from the library, with Undo.
- Exports can be paused and continued. An export that wouldn't fit on the disk says so before it starts.

#### Fixed
- **A damaged file costs only its own book.** Lectrice names the book, and adding its PDF again repairs it.
- A saved book opens also when it can't be cleaned again, and on a full disk.
- An unfinished export goes on when its book was cleaned again meanwhile. It failed before, or mixed two texts.
- **An update of a saved book that is cut short** (the app is closed, the power fails, the disk is full) no longer puts your place and bookmarks at other sentences: the update has
  happened as a whole, or not at all. What a write that was cut short leaves behind is deleted at the next start.

### The newest parts
They answer a test of an earlier build on a real Windows PC. So far they have run only on Linux and on an Android phone.
- **"Library" at the top left of an open book,** always: while it opens, plays or scrolls, and when it can't be opened. Desktop: **Settings** at the top right.
  "Open another PDF…" and "Settings…" are gone from the ⋯ panel.
- **A bookmark sign beside the sentence that is read.** One press saves the sentence, another one opens its card with the note; a press never deletes. The key B and
  "Bookmark" in the ⋯ panel do the same. Reading waits while you write a note and then goes on.
- **Notes on bookmarks:** up to 1,000 characters with their line breaks. They move with the bookmark when a book is cleaned again, and are in the backup; where a note
  is different on both sides, the one changed later stays, and the report says how many gave way. A note is never read aloud, exported or written to a log.
- **No note gets lost** by a press on the sign, an "Undo" on a full disk, or closing the window: a note that couldn't be saved is kept, and the window asks once before it closes.
- **Find** also finds words in your notes.
- **An export no longer waits for books that you opened and left before.** While you listen, the book you listen to still comes first. The time left no longer counts waiting.
- **A chapter title that the end of a page cut in two** is one entry in the list of chapters.
- Sentences go on over a page also in paragraphs that are set further in, and after a comma under a gap.

### Safety
- PDFs are read in a separate program with limits on time and memory. A PDF that breaks it ends in a message, and Lectrice goes on.
- The reading of PDFs, audiobook files and backups, and the link between phone and computer, got stricter checks and limits. Please update both apps.
- The log no longer quotes any part of what was sent to the server.

### Known limits
- Narrow tables without lines between their columns can come out as text.
- Small notes in the margin stand at the end of their page, not beside their paragraph.
- Lectrice is made for books, manuals, reports and papers in English. Posters, slides and other languages are not looked at yet.
- **Going back to an older version** loses book names, bookmarks and the times of places at its next save, and it can't read an
  unfinished export made at one of the new speeds.

### For apps that build on the core
The core needs Rust 1.92. New dependencies: `hayro-syntax`, `ttf-parser`, `miniz_oxide`, `png`, `jpeg-encoder` and `fs4`, under MIT or Apache-2.0; parts of
`jpeg-encoder` are under the IJG license. `NOTICE` names what a program made of the core has to name: the Adobe Glyph List and the Independent JPEG Group.

#### Breaking
- **`Adapters`** has the new fields `figure_source` and `page_source` (both the PDF reader; `page_source` is `None` where PDFs are read in the app's process),
  `openings` (made once, kept when the services are assembled again) and `waiting_places` (`FsWaitingPlaces`).
- **The new crate `lectrice-pdf-worker`** is the program that reads PDFs. App and worker must be of the same build (protocol 3).
- `ReadAloud { skipped_blocks, footnotes }` replaces `read_skipped` in `playback_order`, `SpeakSentenceArgs`, `PrepareArgs`, the export arguments,
  `ExportRecord` and `LectriceMap`. Saved records keep `readSkipped`; `readFootnotes` is off when missing.
- `DocumentMeta` has the new fields `listened_at`, `custom_title`, `bookmarks` and `failed_update`; `DocumentMeta::added` makes a new one. `DocumentSummary` has `pdf_title`
  and `listened_at`, `OpenedDocument` has `listened_at`, `AppState` has `running`.
- `ExportRecord.text` and `NewExport.text` (`ExportedText`) say which cleaning an export is of. `ExportSpeed::ALLOWED_PERCENTS` is gone: `ExportSpeed::all` has every step of 5 % from
  75 to 200, and `ExportSpeed::nearest` rounds.
- `ImportPdf::new` and `GetDocument::new` take `DocumentDeps`; `SaveReadingPosition::new` takes the clock; `DocumentPipeline::new` takes the figure source, and `process` a callback
  that stores images. `DocumentCleaner::clean` and `build_toc` take a deadline and a cancellation (`WorkLimits`) and can end with their errors.
- `DocumentWriter::update_meta` and `update_meta_of` replace `save_position`; `ReadingPosition` is gone.
- In a book's folder a new text waits as `document.next.json` until `meta.json` names it (`nextText`). Whoever reads the files directly can find it there after a crash.
- **New error names:** `PdfReadFailed` (1011), `PdfReaderMissing` (1012), `NotEnoughMemory` (1013), `ImageNotFound` (1103), `PageNotFound` (1104), `TooManyBookmarks` (1105),
  `DocumentDamaged` (1106), `BackupInvalid` (4101) and `BackupTooNew` (4102). Mirrors of the registry need them all.
- `DocumentDamaged` is what `StorageFailed` was for a book whose saved data can't be understood. `StorageFailed` now only means a file that can't be read or written.

#### Added
- Figures: `BlockKind::Figure`, `Block.image`, `PdfFigureSource`, `GetFigureImage`. Pictures that couldn't be drawn at the import are drawn later (`PendingFigures`).
  Design: `docs/2026-12-20-images-spec.md`.
- `BlockKind::Footnote`; `CleanedDocument.removed` (every line that was left out, with the rule that did it); `CleanedDocument.chapters`.
- `GetPageImage`, `ListBookmarks`, `SetBookmark`, `DeleteBookmark`, `SearchDocument`, `RenameDocument`, `GetDocumentSummary`, `ListDamagedBooks`, `MakeBackup`, `InspectBackup`,
  `RestoreBackup`, `CountWaitingPlaces` and `ForgetWaitingPlaces`.
- `SetBookmark` without a note, and `PUT …/bookmarks/{sentenceId}` with `note: null`, only mark the sentence and never touch a note that is there. An empty note takes it away.
- `RestoreReport` counts the notes that gave way to another one at the same bookmark: `notes_replaced` (were here) and `notes_not_used` (of the backup).
- `PlaceAnchor` and `PlaceFinder`: a place that is found again in another cleaning of the same PDF.
- `Cancellation` for imports, updates, pages and searches; `DocumentServices::stop_openings` before the app closes; `DocumentServices::release_memory` for a phone short of memory;
  `delete_unfinished_at_start` for what a killed app left.
- `AudioExporter::space_for` and `AppError::no_room`; `MemoryProbe`; `PdfLimits` has `max_page_texts` and `max_texts`, which a small device should lower.
- `AudioExport.waiting_for_other_speech` (`waitingForOtherSpeech`): a running export that nothing is made of, because other speech has gone first for ten seconds.
- `isOutdated` in a summary says whether opening the book cleans it again. Use it instead of comparing `cleaner_version`.
- HTTP: `GET /api/documents/{id}/summary`, `…/pages/{pageIndex}/image`, `…/bookmarks`, `POST …/search`, `PUT …/title`, `GET /api/documents/damaged`, `POST /api/exports/{id}/pause` and
  `/resume`, `DELETE /api/requests/{requestId}`; `listened` in `PUT …/position`; `readFootnotes` beside `readSkipped`.
- `shared-cases/`: rules that the page and the phone app both test (speeds, sleep timer, way back, step back).

#### Changed
- The cleaner version is 21.
- `lectrice-api` reads PDFs in the program `lectrice-pdf-worker` beside it, so build both (`cargo build --release`). `reader = "in-process"` under `[pdf]` in `config.toml` goes without it.
- The cached audio of a book is deleted when the book is cleaned again.
- There is one read-ahead plan. A sentence asked for in another book or voice drops the queued jobs of the one before; `StopReadAhead` isn't needed for that.
- A sentence that both the read-ahead and an export ask for is made when the first of the two would get it. `CancelHandle::began` says when the engine began with a job.
- **Link protocol minor 1.** Phones with 0.4.0 of the core go on working with a computer of this version, and the other way round.
- An import has five minutes for cleaning and drawing. Reading has a limit of its own, and waiting for another PDF costs nothing.

## [0.4.0] - 2026-11-14

### Core

#### Added
- `KokoroSpeechEngine::voice_catalog()`: the voices without loading a model (for a voice list before the engine is ready).
- `KokoroSpeechEngine::VOICE_COUNT`: how many voices every bundle offers, known before a model is loaded.
- A finished export records its listening length (`AudioExport.duration_seconds`, `durationSeconds` on the wire;
  records saved by older versions load without it).
- `lectrice_api::error::cause_chain` is public, so a shell's own commands log the same fields as the web server.
- Prepare jobs (C21): `SpeechServices.prepare` (`PrepareJobs`: `start`, `stop`, `cancel`, `status`) makes a range of a book
  into the sentence cache at export priority, one sentence at a time, skipping cached ones, and pins the range.
- `AudioRetention::pin` / `unpin` (default: no pins): pinned clips are neither counted in nor deleted by
  `retain_around`'s window. `FsAudioCache` implements them (in memory; the shell pins again after a restart).
- Audiobook source (Android spec 23, C35–C39): M4B exports carry a **Lectrice map** (a top-level `uuid` box with JSON:
  document id, cleaner version, engine, voice, speed, and every spoken sentence's id, text hash and start time).
  `lectrice_domain::audiobook` (`LectriceMap`, `text_hash`, `match_audiobook`: sentence follow-along for the same book,
  remapped by hash across cleaner versions, else chapter titles), `lectrice_infra::export::mp4_map` (`append_map`,
  `read_audiobook`: map, length, `chpl` chapters, title). New error names `AudiobookNotLectrice` 3101,
  `AudiobookOtherBook` 3102, `AudiobookUnreadable` 3103.
- New crate **`lectrice-link`** (Android spec 24, C40–C41; desktop helper): wire protocol v1 (`postcard` messages, u16
  framing, fragment joining, limits), SPAKE2 + Noise `XXpsk3` pairing on a 6-digit code (3 wrong codes close the window,
  10 per hour start a 10-minute wait, stalled attempts free their slot), Noise `IK` sessions with pinned keys, FLAC clips
  (`flacenc` / `claxon`, bit-exact with the WAV encoder's PCM16), "LAN only" address rule. Features: `client` (the phone:
  `pair`, `Session`), `server` (the computer: `Server` over shell-bound listeners, `EngineProvider` / `ClipEngine` /
  `PeerStore` ports, `CpuGate` priorities, per-phone item budget), `testing` (`FaultyLink` proxy). Tests: cacophony
  Noise vectors, a recorded SPAKE2 vector, end-to-end client↔server, link-drop tests, fuzz smoke (+ `fuzz/` targets).
- Computer helper in the core (Android spec 24, C42–C48, milestone H2):
  - `lectrice_domain::SpeechHelper` port (`state`, `open`, `make`, `cancel_all`, `close`; no network words) with
    `HelperEngine`, `HelperItem` (its `Debug` prints the text length only), `HelperState`, `HelperEvent`, `HelperEvents`.
  - `SpeechEngine::revision()` (default `""`); `KokoroSpeechEngine::REVISION` = `"sherpa-onnx-1.13.8/kokoro-1"` and
    `KokoroSpeechEngine::SAMPLE_RATE`. Clips from elsewhere are used only when id, revision and sample rate match.
  - `AudioCache::put_if_absent` (default: `get` then `put`); `FsAudioCache` stores without replacing in one atomic step
    (`persist_noclobber`), so of the phone and its computer the first writer wins.
  - `lectrice_app::speech::HelperFill`: plans 30 listening-minutes ahead (`HELPER_AHEAD_MINUTES`), asks for the
    uncached sentences nearest first within 12 items / 3 minutes in flight, stores clips through the normal encoder
    and cache, cancels the computer's queue on a jump (at most the item being made is wasted), and leaves refused items
    to the phone. `UrgentWait` and `HELPER_NOW_GRACE` (1.5 s): a miss while connected goes to the computer as urgent,
    then races the local engine. `lost_read_ahead_minutes` (green phones keep their setting, others take 30 minutes).
  - `ReadAhead::pause_for_helper` / `resume` / `is_paused`; `ReadAheadOutcome.paused`.
  - `SynthesisGate` port and `SpeechWorker::start_gated`: each job takes its turn at a shell's CPU gate with its own
    priority (the desktop ranks its `Now`, read-ahead and exports against the phones' items).
  - `services::assemble_with(adapters, settings, SpeechOptions { gate, helper, helper_wait })`; `assemble` is
    `assemble_with` with the defaults. `SpeechTicket::wait_timeout`.
  - `lectrice_infra::DeferredSpeechEngine` (+ `KokoroSpeechEngine::deferred`): id, revision, voices and sample rate
    without loading the model; loads on the first sentence or `preload`, can `unload`, refuses a model that isn't the
    promised one.
  - `lectrice_infra::helper::LinkSpeechHelper` (feature `helper-client`, off by default): the `SpeechHelper` over
    `lectrice-link`'s client with reconnects (1, 2, 5, 10, 30, then every 60 s; `retry_now`, `set_addresses`), the
    engine check on `Ready`, and `registry_name`.
  - `lectrice-link`: `client::SocketFactory` with `Session::connect_via` / `pair_via` (Android binds the socket to the
    Wi-Fi network; the link still checks the address before and the peer after), `DirectSockets`,
    `limits::reconnect_delay`, `LinkErrorName::HelperBusy` and `LinkErrorName::ALL`.
  - Prepare through the computer (file 24 §3.13): `PrepareJobs::start_on_helper` sends a pinned range to
    `HelperFill::prepare` (made after the listener's own plan, kept across a lost link; `stop_prepare`,
    `prepare_progress` → `HelperPrepareProgress`); `PrepareJobs::status` reports either kind, `on_helper` tells which.
    **Breaking:** `PrepareDeps` gains `helper`.
  - Registry names (C47): `HelperNotPaired` 5001, `HelperPairingFailed` 5002, `HelperUnreachable` 5003,
    `HelperModelMissing` 5004, `HelperIncompatible` 5005, `HelperBusy` 5006.
  - Tests: the link-drop simulator on a virtual clock (1 000 random runs, no gap, file 24 §13 assertions 1, 3, 4, 5,
    6) and the helper end to end over real sockets through `FaultyLink` (`lectrice-infra/tests/helper_link.rs`).

#### Changed
- **Breaking:** `SpeechServices` gains `prepare` and `helper`; `SpeakSentenceDeps` gains `helper` and `helper_wait`.
- `SpeakSentence` and the read-ahead store clips with `put_if_absent`; when another producer stored the sentence
  first, its clip is the one returned.
- The test profile builds `lectrice-app` optimised (the simulator's thousand runs).
- The polled export reads (`get` / `list`) log at debug level instead of one info line per poll.
- `AudioExporter` gains `attach_map` (default: adds nothing). `FfmpegExporter` implements it for M4B; a shell that wraps
  an exporter must forward it (the desktop's `SwappableExporter`) or its files carry no map.
- `ExportRecord` gains `sentences` and `marked_parts` (serde defaults; a job resumed from parts made before this
  version gets no map).
- **Breaking:** `LinkError::PairingFailed` carries `PairingFailure` (`WrongCode`, `NoCodeShowing`) instead of a text;
  a shell tells the wrong-code screen from "no code showing" by the variant.
- The speech worker makes `Now` jobs lowest sentence first. While nobody listens (no sentence asked for within
  `LISTENER_IDLE_AFTER`, 60 s; `SpeechWorker::note_listener`, which `SpeakSentence` calls), exports go before the
  read-ahead and the read-ahead takes its `SynthesisGate` turn at export priority, so a paused player holds up neither
  an export nor a phone's fill.
- `Debug` of `Document`, `Block`, `Sentence`, `SpeechRequest`, `Audio` and `PeerRecord` shows ids, counts and lengths,
  never book text, samples or a device name.
- `STARTUP_REQUEST_ID` is exported from `lectrice-app`; `LinkSpeechHelper::with_reconnect_schedule` takes another
  reconnect schedule. The workspace license field reads `MIT OR Apache-2.0`, like the license files.
- The book-based tests read the books' file names, expected titles and looked-for text from the gitignored
  `test-data/books/expected.json`, print `skipped: no local book fixtures` without it, and take `LECTRICE_TEST_DATA`.

#### Fixed
- **The phone's model no longer loads in the first-sentence races of a helper session (H4 on the S10+, H5).**
  (a) Play pressed while the link was still connecting (~100 ms): the miss went straight to the local engine and the
  local read-ahead started one item. Now, for `HELPER_CONNECT_WAIT` (1.5 s) after `HelperFill::start`, a miss waits
  for the first connection and the local read-ahead stays paused (`HelperFill::first_link_left`); a reconnect never
  waits. (b) The grace now counts from the moment the link is ready, and while the phone's engine isn't loaded it is
  `HELPER_COLD_GRACE` (3 s): the local path would pay the model load (2.2 s on the S10+) first, and a cold computer
  answered in 1.95–2.06 s. (c) When the link becomes ready while the player waits, the listener's own sentence is the
  first item, sent urgent, so the computer doesn't start on a later sentence first; an urgent item already asked for
  isn't sent again (the computer would make it twice). New: `HelperWait` (`grace`, `cold_grace`, `left`; replaces
  `helper_grace`), `SpeechEngine::is_loaded` (default `true`; `DeferredSpeechEngine` reports its state without
  waiting for a load), `HelperFill::wait_for_change`; `UrgentWait::wait` is gone. Simulator: first-sentence runs
  (link up to 1.2 s, cold computer up to 1.5 s more: the engine never loads; the H4 rule loaded it in most runs),
  a computer that isn't there (local after the connect wait) and one that never answers (local after the cold grace).
- Chapter headings at the top of a page were dropped when each chapter took one page and started with its number
  (`2 Blossom` on PDF page 2, e.g. HTML printed to PDF by Chrome): the numbers were taken for printed page numbers.
  Page numbers are now inferred only from header/footer lines whose shape repeats across pages. Cleaner version 4, so
  saved books are cleaned again.
- A reference list inside a body page was read aloud and became an audiobook chapter. A `References`,
  `Bibliography` or `Works cited` heading whose section opens with numbered entries (`[1] …`, `1. …`) is now shown
  but not spoken, up to the next heading of the same or a higher level, and an export puts a chapter mark only before
  a sentence with something to say. A wrapped chapter title is no longer joined with the section heading under it
  (heading lines join only in the same size, after a numbering label such as `CHAPTER 1`, and never before a line that
  starts with a section number such as `1.1`). A footnote mark after a full stop stays with that sentence instead of
  opening the next one. Cleaner version 5, so saved books are cleaned again.
- `LECTRICE_STORAGE_CACHE_DIR` was refused as an unknown override because `config.toml` leaves the key out.
- ffmpeg errors keep only the last line of its output (earlier lines can echo the metadata file's chapter titles).

#### Security
- `mp4_map::read_audiobook` treats the file as untrusted: box sizes are checked without overflow
  (a 64-bit size could wrap the offset), at most 200 000 top-level boxes are walked, `moov` is capped at 64 MB and
  the map at 8 MB before anything is allocated, only the 16-byte type of a foreign `uuid` box is read, the `mvhd`
  length can't overflow, and the title tag is cut to 1 KB without control characters.
- `LectriceMap::check` (new): a map from a file is refused (the file then reads as a foreign audiobook) unless its speed
  is 50–300 %, its sample rate and length are sane, it has at most `MAX_MAP_SENTENCES` (200 000) sentences, each id
  once, 8-hex-digit hashes, and start times that never go back or past the end. `match_audiobook` applies it too, so
  a timeline never has `end_ms < start_ms` or a zero speed.
- **Web server (`lectrice-api`):** every request to the loopback server is checked before its
  route (`guard::LocalAccess`, `app::build_local_app`). `Host` must be `localhost`, `127.0.0.1` or `[::1]` with the
  server's port (or the configured page's own loopback host, for a dev server that proxies `/api`), so a page that
  reaches the server through DNS rebinding is refused. `Origin`, when sent, must be `server.allowed_origin` or the
  server itself; `POST`, `PUT` and `DELETE` need it, so a cross-site form or multipart upload is refused; a
  `Sec-Fetch-Site: cross-site` request without an allowed `Origin` is refused too. Refusals are `RequestForbidden`
  (1009, HTTP 403). **Scripts that change data with `curl` now need `-H 'Origin: http://localhost:5173'`**; reads
  (`curl localhost:7878/api/health`) work as before. `build_app` stays unguarded for shells that route requests in
  process (the desktop bridge checks its own host).
- **PDF import limits (`lectrice-infra`):** `PdfLimits` (default 20 000 pages, 20 million
  characters, 5 minutes; `PdfiumTextSource::with_limits`, `read_runs_within`). A PDF past a limit fails with the new
  `PdfTooComplex` (1010, HTTP 422) instead of holding the import thread or the memory. The time limit is checked
  between pages and every 4 096 characters; a single PDFium call that never returns can't be interrupted in process.
- **`lectrice-link`:**
  - Sample rates outside 8 000–48 000 Hz are refused in `Welcome`, `Ready` and `Clip` (every clip bound is
    `seconds × rate`: a paired computer that named 4 GHz could make the phone reserve gigabytes), and `decode_clip`
    never sizes its output beyond the longest clip the protocol allows.
  - The phone no longer queues what it didn't ask for: unasked `Ready` / `Refused` answers end the session, and at
    most 8 unread `Load` events are kept. The session's sample rate is noted on the thread that reads the clips (a
    clip right after `Ready` could be judged before the rate was known).
  - **Fixed: the computer dropped a phone in the middle of a long stream of clips.** The phone sent its pings only
    when a read timed out, so while clips kept arriving (no 200 ms pause) for longer than `dead_after` it sent
    nothing and was taken for gone. It now checks after every frame too.
  - A wrong pairing code is reported as "wrong code" also when the computer hangs up before the phone has sent its
    hello (it was a network error then: "the computer isn't reachable").
  - Per phone, the computer keeps at most 256 waiting items (`MAX_QUEUED_ITEMS_PER_PHONE`), stops making clips while
    8 MB of them wait unread (`CLIP_BACKLOG_BYTES`, answered `HelperBusy`), and ends a session with 16 MB unwritten
    (`MAX_OUTBOX_BYTES`): a phone that floods pings or asks for clips and never reads can't grow the computer's memory.
  - Pairing: the phone is saved **before** it is told it is paired and only while its window is still open, so the
    attempts that outlive the third wrong code can't pair, two right codes in one window save one phone, and a phone
    that hears "paired" can connect at once. Wrong codes from such late attempts still count towards the hourly limit.
    One attempt per address at a time.
  - Floods: at most 4 handshakes under way per address (`MAX_HALF_OPEN_PER_ADDRESS`); the per-address back-off list
    is capped at 1 024 entries and forgets old failures (it grew without limit, and three failures spread over days
    blocked an address). The back-off now stops sessions only: a phone the computer forgot can pair again at once.
  - Ids, versions, revisions, voice ids and error names with control or direction-changing characters are refused
    (they reach the other side's logs and screens).
  - `testing::RawPhone` / `RawComputer` (feature `testing`): hand-driven peers for malicious-peer tests
    (`tests/hostile.rs`: floods, never-reading phones, replayed frames and handshakes, garbage, lying clips).
- `LinkSpeechHelper` (`lectrice-infra`): a computer that takes the phone and drops it at once, again and again, is
  retried on the 1-2-5-10-30-60 s schedule. Before, each short session restarted the schedule (a retry every second
  for ever), and `Bye(engine_switch)` was answered with no wait at all (a busy loop). A session counts as stable
  after twice `Timing::dead_after` (30 s).
- The web server makes its data and cache folders the user's only at start (`0700` on Unix, also for folders an
  older version made).

### Web app
- Desktop build: the voice model choice offers **Fast** (recommended), Full quality and Small; the settings dialog
  gains a **Phone** tab for the computer helper (on/off, pairing code, paired phones, forget) and the keyboard
  shortcuts in About.
- The whole core error registry is mirrored once (`src/config/errorRegistry.ts`), checked against the core by
  `tests/errors.test.ts` (`LECTRICE_ERROR_RS`); an unknown error keeps its message.
- Startup, crash, refused-command and voice-sample failures are shown instead of a blank or silent screen; "Show more"
  and the voice list offer a retry; export polling survives a failed look and shows the measured audiobook length.
- Play waits for the voice list and fetches the current sentence first; an unreadable file never stalls an import.
- Accessibility: one live region announces toasts and imports, settings tabs are one tab stop with arrow keys, one
  Escape closes only the dialog, focus returns after a rename, reader shortcuts stay quiet under a modal dialog, and
  field, menu and switch edges have 3:1 contrast.
- Percents and times left are written as in the Android app ("34 %", "35 h 6 min left"); scrollbars are hidden in
  the web build too; the mock API is left out of http builds.

## [0.3.0] - 2026-10-25

Prepares the core and the web app for the desktop app (`lectrice-desktop`). No trait or saved format changes.

### Core

#### Changed
- `assemble()` no longer purges removed books. A shell assembles again on every engine reload, so a book removed just
  before a model switch lost its undo window. Shells call the new `lectrice_app::services::purge_removed_at_start`
  once, after the first `assemble` (the web server, the desktop app and the Android FFI do).

#### Fixed
- `FfmpegExporter` starts ffmpeg with `CREATE_NO_WINDOW` on Windows, so an export from a GUI app no longer flashes a
  console window.
- `lectrice-api` compiles for Windows: SIGTERM is only listened for on Unix; Windows stops on Ctrl+C. The core
  crates and `lectrice-api` pass `cargo xwin clippy --target x86_64-pc-windows-msvc -- -D warnings`.

### Web app
- A `platform` module (`src/platform/`): `web` (the default) or `desktop`, picked by `VITE_PLATFORM` at build time.
  It gives the API base URL and the export formats. `npm run build -- --mode desktop` (`.env.desktop`) builds for
  the desktop app: the API on the `lectrice` scheme through `@tauri-apps/api` (2.12.4), M4B only. The desktop code
  is loaded with a dynamic `import()`, so the web build contains none of it.
- Media keys and the browser's media controls (`navigator.mediaSession`): play, pause, next and previous sentence,
  with the book title and the playing state.
- `importPdf` sends the multipart body as bytes (`ArrayBuffer` + its `Content-Type` with the boundary) instead of
  a `FormData` holding the `File`. WebKitGTK crashed when a custom-scheme request body held a File or Blob; the web
  app sends the same bytes as before.

## [0.2.0] - 2026-10-24

### Core

#### Added
- A table of contents per document (`toc`: title, level 1–3, first sentence, page), from the PDF outline when it
  matches the headings, otherwise from the detected headings. Cleaner version 3, so saved books are cleaned again.
- `lectrice_app::services`: `Adapters`, `Settings`, `Services`, `assemble()` and the `DocumentServices`,
  `SpeechServices` and `ExportServices` structs, moved from `lectrice-api` so every shell wires the core the same way.
- Resumable exports. An export is written as numbered parts of about 10 listening-minutes and the finished parts are
  recorded in its export record. New `paused` state; `PauseAudioExport` keeps the finished parts,
  `ResumeAudioExports` queues paused exports again, and starting the same export again continues it.
  `CancelAudioExport` deletes the parts.
- `AudioExport` gains `partsDone` and `partsTotal`; `ExportRecord` gains `parts` and `chapters`.
- `lectrice_app::speech::playback_order(document, read_skipped) -> Vec<SentenceId>`: the one playback order for
  the player, the read-ahead and exports.
- `lectrice-infra` features: `pdfium`, `kokoro`, `sherpa-static` and `ffmpeg-export` (all on by default).
- `KokoroSettings::provider` (the onnxruntime execution provider: `cpu`, or `xnnpack` / `nnapi` on Android).
- Error names for both apps: `ModelMissing` (4001), `ModelDownloadFailed` (4002), `ModelChecksumMismatch` (4003),
  `StorageFull` (4004), `ExportPaused` (4005) and `FileUnreadable` (4006).
- Exports with a baked-in speed (75–200 %, `ExportSpeed`): a new `TimeStretch` / `TimeStretcher` port and its adapter
  `SonicTimeStretch` (a Rust port of Sonic's speed path, Apache-2.0; feature `time-stretch`, on by default). Chapter
  marks are timed from the 1x audio and divided by the speed.
- `KokoroSettings::variant` (`Fp32` keeps the id `kokoro-v1.0`, `Int8` is `kokoro-v1.0-int8`, so their clips never mix).
- Exports tied to an engine (`AudioExport.engineId`, `StartAudioExportArgs.engine_id`); a job for another engine waits
  in the queue (`waitingForEngine`).
- Partial exports (`ExportRange`, `range_label`) and `EstimateAudioExport` (length, cached part, cumulative offsets per
  TOC entry and per part).
- Pause reasons (`PauseReason`: user, system, storage full, engine switch), `stage` (parts / assemble) and `error` on an
  export; `PauseAudioExports` (all), `ResumeAudioExport` (one, any reason).
- `ListAllAudioExports`, `DeleteAudioExport`, `MarkExportSaved`; `AudioExport` gains `title`, `fileBytes`, `location`.
- Read-ahead control: `StopReadAhead`, `StopAllReadAhead`, `SetReadAheadMinutes`, `SpeakSentenceArgs::plan_ahead`, and
  `SpokenSentence::ready_ahead_ms`.
- `SpeakVoiceSample` (one fixed sentence, `VOICE_SAMPLE_TEXT`, kept on disk through a new `VoiceSampleCache` port;
  adapter `FsVoiceSampleCache`) and `GetSpeechStats` (median real-time factor of the last 50 sentences).
- Removing books: `RemoveDocument` (hidden at once), `RestoreDocument`, `PurgeRemovedDocuments` (also run by
  `assemble` at start), `ClearDocumentAudio`; importing a removed, not yet purged PDF restores it.
- `GetStorageUsage` (library, cache and exports, per book) and `ClearAudioCache`; `lectrice_app::services::LibraryServices`
  (`Services.library`) holds these and works without a speech engine.
- `DocumentSummary.cleaner_version` and `DocumentServices::current_cleaner_version()`.
- `FsAudioCache` can live in its own folder (`cache_dir`); a missing, empty or unreadable clip is a miss, and `refresh`
  re-reads the folder.
- A full disk is raised as `StorageFull` (with `StorageFailed` behind it) by every file adapter and by the ffmpeg
  exporter.
- `lectrice_app::CORE_VERSION`: the core's version (the workspace version), for a shell to report (the Android FFI's
  `core_version()`).

#### Changed
- **Breaking:** `AudioExporter` now has `begin_part`, `assemble` and `discard_parts` instead of `begin`, and
  `ExportWriter::finish` returns an `ExportPart`; chapter marks go to `assemble` instead of `start_chapter`.
  `ExportTarget` gains `export_id`.
- **Breaking:** `export_plan` takes `part_minutes`; `ExportSettings` gains `part_minutes` (default 10).
- **Breaking:** the old `playback_order` (with block indexes) is now crate-private as `playable_in_order`.
- `FfmpegExporter` writes 16-bit mono WAV parts and joins them with one ffmpeg concat (MP3, or M4B with chapters).
- An export a stop interrupted is now `paused` (it was `failed`); the desktop server resumes it at start.
- `ExporterUnavailable` now reads "Audio export isn't available."; the ffmpeg detail stays in the log.
- The workspace `sherpa-onnx` dependency no longer turns on `static`; `lectrice-infra`'s `sherpa-static` does.
- `PdfiumTextSource::new` documents that a bare library name lets the system linker find pdfium.
- **Breaking:** `AudioExporter` also has `parts_bytes` and `delete_file`; `ExportTarget` gains `engine_id`, `speed`,
  `range` and `file_stem` (the exporter names the file `<file_stem>.<ext>`).
- **Breaking:** `AudioRetention` also has `usage`, `clear`, `remove_document` and `refresh`; `DocumentReader` has
  `list_removed` and `library_usage`; `DocumentWriter` has `set_removed` and `delete`. A removed document is invisible
  to `find`, `find_summary` and `list_recent`.
- **Breaking:** `StartAudioExportArgs` gains `speed`, `engine_id`, `range`, `range_label`; `PauseAudioExport` takes
  `PauseAudioExportArgs { id, reason }`; `ResumeAudioExports` only resumes system and engine-switch pauses.
- **Breaking:** `ExportDeps` takes `speech: Option<ExportSpeech>` and `time_stretch`; `ExportSettings` gains
  `short_file_names`; `StartAudioExport::new` takes `StartAudioExportDeps`; `ReadAhead::new` takes `ReadAheadDeps`;
  `SpeakSentenceDeps.read_ahead` is an `Arc`; `export_plan` takes `PlanOptions`; `Adapters` gains
  `speech_engine_load_ms`, `voice_samples` and `time_stretch`; `Services` gains `library`.
- A `StorageFull` at any export step (writing a part, saving the record, assembling) pauses the export and keeps its
  parts; other errors still fail it.
- Export chapter marks come from the TOC entries of level 1–2 (titles cut at 120 characters), or from the headings when
  a book has no TOC (C23). When a part and its first chapter start at the same sentence, the chapter's title is kept.
- Same-file rule for exports: document, voice, format, engine, speed and range.
- `FsAudioCache::open` takes the cache folder (the desktop passes its data folder, so nothing moves).
- `ImportPdf` no longer logs the file name (it can be a book title); the import log has the request id and the size.

#### Migration
- Export records saved by 0.1 or an earlier 0.2 build load as they are: no engine id means the loaded engine, a paused
  one without a reason is a system pause, a done one gets its file as `location`, the speed is 100.
- `meta.json` files without `cleanerVersion` read it from `document.json`; without `removedAt` the book isn't removed.
- An `AudioExporter` adapter implements `begin_part`, `assemble`, `discard_parts`, `parts_bytes` and `delete_file` and
  names the file from `ExportTarget::file_stem`; see `FfmpegExporter`.
- An `AudioRetention` adapter implements `usage`, `clear`, `remove_document` and `refresh`; see `FsAudioCache`.
- A shell builds `lectrice_app::services::Adapters` and `Settings` and calls `assemble`, then calls
  `exports.resume` when it is ready for paused exports to continue. A shell with one engine sets
  `ExportSettings::short_file_names` to keep 0.1's export file names.
- `Settings::upload_max_bytes` is now `import_max_bytes`.

### Desktop server
- New `[speech] provider` config key (default `"cpu"`).
- Optional `[storage] cache_dir` (default: `data_dir`) for the sentence audio and voice samples.
- The startup log (`Config loaded`) includes `core_version`.
- `backend/build-release.sh`: a release build with `--remap-path-prefix`, so the binary has no `/home/<user>/...`
  paths (Cargo's `trim-paths` isn't stable yet).
- The `clean` dev command logs the document id and the output folder instead of the PDF's file name and output paths.
- `DELETE /api/documents/{id}` removes a book with its position and audio (export files stay), and
  `GET /api/voices/{voiceId}/sample` plays a voice's sample.
- `AudioExport` JSON gains `speedPercent`, `engineId`, `range`, `rangeLabel`, `title`, `pausedBy`, `stage`, `error`,
  `fileBytes`, `location` and `waitingForEngine` (and `status` may be `paused`); `DocumentSummary` gains `cleanerVersion`.

### Web app
- Chapters: a closable whole-book outline rail on wide screens, a bottom sheet elsewhere, and
  "Ch. 7 · Title · p. 213" in the player pill.
- The API types follow the new export and summary fields; a paused export shows as "stopped", and "Try again"
  continues it from its finished parts.

## [0.1.0] - 2026-10-23

The first release: PDF → cleaned reading view → Kokoro `af_heart` reading sentence by sentence, with read-ahead,
an audio cache, reading positions, recent documents and MP3/M4B export.

[Unreleased]: https://github.com/kia-salvati/lectrice/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/kia-salvati/lectrice/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/kia-salvati/lectrice/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/kia-salvati/lectrice/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/kia-salvati/lectrice/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/kia-salvati/lectrice/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/kia-salvati/lectrice/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/kia-salvati/lectrice/releases/tag/v0.1.0
