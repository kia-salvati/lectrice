# Lectrice: quality-of-life features, spec (2026-12-23)

Status: **features and defaults approved by the user, screens not picked yet.** Nothing is built.
Screens: `design/2026-12-23-quality-of-life-options.html` (names like "F5 A"). This spec describes the recommended
options; where another pick changes the logic, the feature says so. Numbers are those of
`research/2026-12-23-quality-of-life-features.html`; **14 features: 1–12, 14 and 15.**

Code read: `lectrice-core-android` (core `backend/`, web page `frontend/`), `lectrice-desktop-images`,
`lectrice-android-images`, on 2026-12-23, while the remembered voice and "Cancel while a PDF opens" were landing there.
Targets marked **(target)** are not measured. Facts marked **(to check)** were not tried on a real system.

## 0. Decided by the user

| Topic | Decision |
|---|---|
| Speed | one speed for all books, on desktop and phone, like the voice |
| Finer speeds (14) | approved 2026-12-23, desktop and phone |
| Awake during an export (9) | only while the computer is plugged in |
| Step back (6) | only after a pause of 5 minutes or more, with a switch |
| Backup (11) | places, bookmarks, book names and settings; no PDFs |
| "Say this word like that" (13) | later, with its own flow and design; §17 says what to keep open for it |

**Screens picked (user 2026-12-23): option A for every feature, and for F8 also option C on the phone:** holding a
sentence opens a small menu with "Bookmark this sentence" and "Play from here", beside the Bookmark button of option A.
If the sentence already has a bookmark, the menu says "Remove bookmark". The computer gets option A only.

## 1. Where each rule lives

1. **The core (Rust)** owns every rule that reads the whole book, writes to disk or handles untrusted input: search,
   bookmarks, book names, places that survive a re-clean, backup, page drawing, the allowed speeds.
2. **Each player** owns the rules that must answer inside a key press and only need what is already in memory: back after a
   jump, step back, sleep timer, keys. They exist twice (TypeScript, Kotlin), as `toc.ts`/`Toc.kt` do today, and
   **both run the same case table** (§16), so they can't drift apart.
3. **Desktop only** (`lectrice-desktop`): power, notifications, file arguments, native dialogs, each behind a port with one
   adapter per OS, chosen only in `src-tauri/src/composition/platform.rs`.
4. The page never gets a file path. The PDF worker is the only code that opens a PDF for drawing.
5. Nothing here logs titles, file names, bookmark names, search words, sentence text or backup contents. Ids, counts, sizes
   and durations only.

**What is stored, and where**

| Data | Desktop | Phone | In a backup |
|---|---|---|---|
| Reading place + when it was last *listened to* | core `library/<docId>/meta.json` | same | yes |
| Bookmarks, own book name | `meta.json` | same | yes |
| Places waiting for their PDF | core `waiting-places.json` | same | yes (passed on) |
| Speed, voice, read-aloud switches | page storage `lectrice.speed`, `.voice`, `.readAloud` | `settings` preferences | yes |
| Text size, theme, step back | `lectrice.textSize`, `.theme`, `.stepBack` | `settings` preferences | yes |
| Letter keys on or off, stay awake while listening | `lectrice.letterKeys` and the page's switch for staying awake | – | yes (desktop settings; the phone leaves them alone) |
| Back target, sleep timer, search text, page pictures | memory | memory | no |

New `meta.json` fields are optional, so old files load: `listenedAt`, `customTitle`, `bookmarks`. **Going back to an older
app version loses them** at its next write, because old code writes only the fields it knows. Accepted; say it in the
CHANGELOG.

## 2. Places: the shared base (needed by 1, 5, 6, 8, 11)

### 2.1 Place anchor
A sentence id is only valid for one `cleanerVersion`. A place that leaves the document (backup) or outlives it (re-clean) is
an anchor:

```rust
pub struct PlaceAnchor { pub sentence_id: SentenceId, pub page_index: u32, pub text_hash: String, pub cleaner_version: u32 }
pub fn anchor_of(document: &Document, id: SentenceId) -> Option<PlaceAnchor>;
pub fn locate(document: &Document, anchor: &PlaceAnchor) -> Option<SentenceId>;
```

- New file `lectrice-domain/src/places.rs`. `text_hash` is the existing function of `audiobook.rs` (move it to its own small
  file; both use it), applied to the **shown** `text`, never to `spoken_text()` (reason: §17).
- `locate` keeps the order of today's `documents/relocate.rs`: same hash nearest in page, then in id → first sentence of the
  page → last sentence before the page. With the same `cleaner_version` and an equal hash at that id, the id is taken as it is.
- `relocate(old, new, id)` becomes `anchor_of` + `locate`. Its test table stays and must give the same answers.
- The hash has 32 bits and is not unique; that is why page and id decide between equal sentences.

### 2.2 What a saved place says
`ReadingPosition { sentence_id, listened_at: Option<Timestamp> }`. The client sends `listened: bool` with every save; the
core stamps the time with its `Clock`.

- `true`: the sentence was being read aloud (saves while playing, pause, sleep timer, book closed while playing).
- `false`: the person moved there (a jump or a step while paused). It **clears** `listenedAt`, so feature 6 never steps back
  after a jump.
- `PUT /api/documents/{id}/position` gets the optional field `listened` (missing = `false`). `Document` and
  `DocumentSummary` answers get `listenedAt | null`. FFI: `save_position(id, sentence_id, listened)`.
- Both savers skip a write when the sentence hasn't changed (`lastSavedRef`, `PositionSaver.saved`). They must compare
  **both** values, or a pause right after a jump would never record that it was listened to.

### 2.3 Re-clean
`DocumentWriter::replace` already maps the position with `moved` in the same locked write as `meta.json`. Bookmarks go
through the same closure **in the same write**. Two bookmarks that land on one sentence become one: the named one wins,
else the older one. A bookmark that can't be placed goes to the start of its page, never away. `customTitle` and `listenedAt` are
copied as they are.

**Depends on this code:** `SaveReadingPosition`, `DocumentMeta::merged_with_*`, `StoredMeta`, `CachedLibrary`, the fakes in
`lectrice-app`, `pipeline.reclean`, both page savers, `CoreLibraryRepository`, and the helper computer (it saves no
positions, so no change).

## 3. Everything that moves you in the book

One table, so no feature invents its own rule. **Jump** = can offer "Back" (feature 1).

| Action | Jump? | `listened` | Follow-scroll | Play/pause |
|---|---|---|---|---|
| Tap a sentence, block, chapter, section, slider, search result, bookmark, chapter key | yes | false while paused | on | kept |
| "Back to p. 37" / Alt+← | no; afterwards there is nothing to go back to | false while paused | on | kept |
| Previous / next sentence or paragraph | no | false while paused | on | kept |
| Playback goes on by itself | no | true | as it is | – |
| Step back after a pause (6) | no | true | on | plays |
| "Finished · play to start over", "read aloud" switches, voice, speed | no | as playback | as it is | kept |
| Looking at the original page (7) | moves nothing | – | – | kept |

Implementation: `usePlayback` and `Media3PlaybackController` get **one** entry, `moveTo(target, kind)` with
`kind: 'step' | 'jump' | 'back'`. Today `jumpTo` serves steps too (`step → jumpOnMain`), so splitting this is the first
change, without any visible effect.

## 4. Feature 1: back after a jump (both)

**Behaviour**
- After a jump of **more than 5 sentences** in playing order, "Back to p. {label}" shows for **10 seconds** (label of the
  place left). While the pointer or keyboard focus is on it, the time stands still.
- The target is **the last place you were really listening or reading**, not the last jump. A second jump soon after the
  first keeps the first target, so searching through five results still leads back in one press. The target is replaced only
  when you *settled* at the new place: 3 sentences finished there, or 30 s of playing.
- Pressing it jumps there and offers nothing more: the place you just left was only looked at. The next jump of more than 5
  sentences leads back to where you are then.
- After 10 s the button goes; the target stays. It is reachable with Alt+← (12) and as the first line of the chapter list,
  until you settle or the book is closed.
- If you get within 5 sentences of the target by yourself, it is forgotten.

**Edge cases:** target gone from the order ("read aloud" changed) → next playable sentence. Phone: "Back to current" (right)
and "Back to p. 37" (left) can both show; at 200 % font or under 360 dp they stand above each other. The computer's toast
goes above the button. Listen view: same button above the thumb zone. TalkBack and screen readers: announced once, politely; pill
custom action "Back to page 37". Jumps from the lock screen don't exist (only steps).
**Stored:** nothing. The wrong place is saved as today; closing the app within seconds of a wrong tap still keeps the wrong
place (accepted: rare).
**Core:** nothing. **Clients:** a pure `jumpHistory` (`frontend/src/utils/jumpHistory.ts`, `core/model/JumpHistory.kt`), owned by
the playback hook and the phone's controller, so jumps made in the Listen view count too.
**Depends:** `ReaderScreen.andFollow`, `MiniPlayer`, `DesktopCornerCard` placement; `ReaderViewModel.jump`,
`ReaderScreen.kt`, `ListenView.kt`.
**Tests:** case table (§16); component test: 10 s, focus holds it, after a press nothing is offered.

## 5. Features 2 and 14: one remembered speed, in finer steps (both)

**Range and step:** 0.75× to 2×, step **0.05×**, 26 values; stored as whole percent (75, 80 … 200).
- *Step:* 0.05 is what Audible's Android app is reported to use for fine tuning, and what the quoted listener asks for. 0.1 would lose 1.25 and
  1.75, which people have saved. Every speed of today is on the 0.05 grid.
- *Range:* unchanged. Above 2× slow phones can't make speech fast enough, and it was not approved. Below 0.75× the stretched voice gets rough, and
  nobody asked for it.
- *Percent, not decimals:* 1.1 can't be written exactly as a binary number; adding 0.05 ten times drifts.
- A stored value that is not on the grid (edited, or from a future version) is rounded to the nearest step inside the
  range. Today `PlaybackSpeed.fromPercent` answers **1×** for anything it doesn't know; that must change.

**Showing it:** "1×", "1.1×", "1.15×" (no trailing zeros).
- Pill: as today, only when it isn't 1× (phone: from 400 dp).
- Panel, player sheet, Listen view, phone settings, phone export: **F14 A**, one control: − value + with the six known
  speeds as shortcuts. In between, no shortcut is marked. At the ends − or + is disabled. In the Listen view's sheet a
  shortcut closes the sheet as today, − and + keep it open.
- Holding ▶ (phone): the six speeds, plus your own speed between them when it is another one.
- Screen readers: a slider role, "Speed, 1.1 times", each step 0.05.

**One speed for all books:** the desktop stores it like the voice (`lectrice.speed`, a `useStoredSpeed` beside
`useVoices`). On the phone `bookSpeed`/`setBookSpeed` go away and `defaultSpeed` becomes `speed`; the settings line reads "Speed",
subtitle "1.1× · for all books". **Moving old phones over:** the speed of the last played book wins, else the
default; then the per-book keys are deleted. Library times use the one speed. The "Set 1.1×" button of the slow-phone tip
changes it for all books; it now offers the highest step that plays smoothly (rounded **down**).
**Audiobook as sound source (phone):** as today, `playerRate = speed ÷ file speed`; any two steps work.

**Export:** an export starts at 1×, not at the listening speed (the player can still change it). The phone gets the same
control; the desktop has no speed choice in its export today and keeps none.
**Core:** `ExportSpeed::ALLOWED_PERCENTS` becomes the rule 75–200 in steps of 5 (one constant each for min, max, step).
`GET …/audio?rate=` already takes 0.75–2. Read-ahead scales with any rate. Audiobook maps already accept 50–300 %.
**Depends:** `config/constants.ts` (`PlaybackSpeed` type), `SpeedPicker`, `playerStatus.ts`; Kotlin `PlaybackSpeed` is an
**enum used by position** (`entries[it]`, `ordinal`) in `Pill.kt`, `PlayerSheet.kt`, `ListenView.kt`, `ExportPage.kt`,
`SettingsScreen.kt`, `ReaderViewModel.banner`: it becomes a value class with a percent, and those lists use a separate
`SPEED_SHORTCUTS`. File names of exports carry the percent already.
**Going back to an older version:** a stored 110 reads as 1× there; an unfinished export made at 110 % can't be read by it.
**Tests:** the grid (all 26, rounding, both ends); Sonic at all 26 (length within 1 %, pitch kept; today four are tested);
an old 125 stays 125; migration of per-book speeds; label format.

## 6. Feature 3: text size and theme (desktop)

**Behaviour:** seven sizes of the reading text: 15, 17, **19** (today), 22, 26, 32, 38 px. The first five are the phone's;
the last two exist because Android adds its own font scale up to 200 % and a desktop window has nothing like it (38 = 200 %). A− and A+ in the
panel (**F3 A**) and in Settings → Reading, Ctrl + and Ctrl − (also numpad, and Ctrl = which is + without Shift), Ctrl 0
= default. Theme: System, Light, Dark, in Settings → Reading. Both apply at once and are remembered.
- Headings, lists, notes, footnotes and captions grow by the same factor; the page around the text does not. Code and tables grow to at
  most 1.25 × and scroll sideways. Pictures keep the column's width.
- The column is about 34 em wide, at most the window minus the page-number margin and the chapter list, so lines keep about 65–70 characters.
- The sentence being read stays at the same height in the window when the size changes.

**Edge cases:** page numbers beside the text keep their size and stay in the margin; under 720 px they are inline as
today. In a **web browser** Ctrl +/− belongs to the browser: the keys are taken only in the desktop shell (its web
view has zoom keys off by default). A flash of the wrong theme at the start must not happen: a tiny classic script file
in the page's head sets `data-theme` before the first paint (the CSP allows files from the app, not inline code).
**Stored:** `lectrice.textSize` (px), `lectrice.theme`. **Core:** nothing.
**Depends:** `tokens.css` (dark values hang on `prefers-color-scheme`; use `light-dark()` + `color-scheme`, or a second
selector if the oldest supported WebKitGTK lacks it **(to check)**), `ReadingView.module.css` (headings and block gaps are in
`rem` and must become `em`), `FigureView`, `SkippedBlockView`, `PageMarker.module.css`, `WIDE_SCREEN_QUERY`, `useFollowScroll`.
**Tests:** size steps and rounding; screenshots at the smallest and largest size with picture, table, code, footnote, at 720,
900 and 1240 px, light and dark; contrast of both themes unchanged.

## 7. Feature 4: sleep timer (desktop)

The phone's rules (`docs/android-logic/15-sleep-timer.md`) as they are: Off, 15, 30, 45 min, 1 h, end of chapter; counts
only while playing; the current sentence ends, the last 3 s fade; pauses, resets to Off, volume back to full; a book change cancels
it; not kept after a restart; end of chapter follows a jump to another chapter and is disabled without chapters.
**Desktop only:** the panel's line shows "Stops at 23:41" while it runs; the pill gets "☾ 28 min" as a fixed last part (moon
only for end of chapter; the chapter name shrinks first). Time is measured by the clock between ticks, not by counting ticks, because web views slow
down timers of hidden windows; it is checked at every sentence end too. "Preparing audio…" does not count.
**With 6:** a pause made by the timer counts as a normal pause, so next evening Play steps back.
**With 9:** the timer doesn't touch exports. When it has fired and no export holds the computer awake, the computer may
sleep as usual.
**Read-ahead:** the phone stops it at once; the desktop makes at most 10 more minutes and ends, so no new route.
**Core:** nothing. **Depends:** `usePlayback` (its `ended` handler goes to the next sentence), `playerStatus.ts`,
`readerText.ts`, `useMediaSession`. **Tests:** case table with a fake clock: pause in the middle, last sentence, end of chapter, jump, finished book.

## 8. Feature 5: find a word in the book (both)

**Behaviour (F5 A):** the field of the chapter list finds chapter titles **and** text. From 2 characters (after trimming),
150 ms after the last key. Results: "Chapters · 1", then "In the text · 31", in book order, each with some words around
the match (match bold) and the page. A press jumps there (feature 1 brings you back); on the computer the list stays
open, on the phone the sheet closes. ↑ ↓ move in the list, Enter jumps, Esc clears, then leaves. Moving through the list
alone never moves the book. Matches in the visible text are underlined until the field is cleared.
Books without chapters get the panel too (today it is hidden): Ctrl+F opens it, empty but for the field and bookmarks.
Reached by: Ctrl+F; "Find" in the panel and in the phone's sheet (2 taps); Listen view → Chapters.

**What matches:** all shown text: headings, paragraphs, notes, footnotes, captions, code, tables. Capital letters, accents, kinds
of quotes and dashes, ligatures, soft hyphens and line breaks don't matter. No whole-word or pattern search. A phrase
may cross two sentences of one block; the result belongs to the sentence where it starts. Raised and lowered digits match plain ones.
**Result in text that isn't spoken** (a caption, code with reading off): the view scrolls to the match itself; the reading place is the next
spoken sentence, as for a tap there today.

**Core:** pure `lectrice-domain/src/search.rs` (`fold`, `find`), use case `SearchDocument { id, query, offset }` →
`{ total, items: [{ sentenceId, pageIndex, before, match, after }] }`, 100 per page. Text on both sides of a match is cut at
characters, never inside one.
Route: **`POST /api/documents/{id}/search`** with the words in the body: a GET would put them in the address, where logs and history see
them. FFI: `search_document`. The service logs the length of the query and the number of matches, nothing else.

**Never freezing a 1,000-page book:** the search runs in the core, off the page and off the main thread. The folded text of the *last searched* book is kept in
memory (about the size of its text, a few MB) and dropped with the book, after a re-clean, or under memory pressure on the phone. A newer query cancels the older one (`Cancellation`, checked per
block; the page already sends request ids). The clients draw only visible rows. Targets on 1,000 pages: first search
under 1 s, later ones under 150 ms on the desktop and 300 ms on an S10+, no dropped frame while typing **(target)**.
**Edge cases:** more than 9,999 matches: count shown as "9,999+". No match: "Nothing found for “…”." A query over 200
characters is cut. Book removed or re-cleaned meanwhile: the list is emptied and searched again.
**Depends:** `CachedLibrary::find` clones the whole document per call; search needs a shared `Arc` (new reader method `find_shared`), else each key press copies the book.
`ChaptersRail`, `ChaptersSheet`, `useChaptersPanel(hasToc)`, `filterTocTree`; `ChaptersSheet.kt`, `Toc.searchOutline`.
**Tests:** folding table (é, ﬁ, soft hyphen, ’ and ', — and -, ², capital İ); phrase over two sentences; order and paging; cancel; a generated 1,000-page document with a time limit.

## 9. Feature 6: a short step back after a long pause (both)

**Behaviour:** Play after **5 minutes or more** without listening starts one sentence earlier; if that sentence has fewer than 40
characters (a heading, "Table."), two earlier. Never more than two, and never over the start of a chapter or section of the
contents. Switch "Step back after a long pause", on by default, Settings → Reading (computer) and → Listening (phone).
**Pause length** = now − `listenedAt` (§2.2), also after a restart or on the next day. Not applied when: the switch is off; you moved while
paused (`listenedAt` is empty); the book is finished; the clock went backwards; the first sentence is current; Play follows a voice sample
or a voice, speed or "read aloud" change.
**The current sentence** then starts from its beginning after the repeated one. After a short pause nothing changes: it goes on
in the middle of the sentence as today.
**Phone:** play from the lock screen, a headset or a car must do the same. Those commands reach the player through
`SentencePlayer` in `PlaybackService.kt` and **not** through `Media3PlaybackController.play()`, so the rule is hooked where
both meet (`SentencePlayer.play` / `setPlayWhenReady` ask the controller first). A phone call longer than 5 minutes counts as a pause.
**Audiobook source:** the same by sentences when the file follows sentences; otherwise not applied.
**Exception to a rule:** R3.2 "heard once" gets this one exception (§18).
**Core:** only `listenedAt`. **Depends:** `play` in `usePlayback`, `PositionSaver`, both settings screens.
**Tests:** case table: 4:59 / 5:00, short previous sentence, chapter start, jump while paused, restart, clock set back, switch off.

## 10. Feature 7: see the original page (both)

**Behaviour (F7 A):** the page number beside the text is a button; also "See page" in the panel and sheet (page of the
current sentence), and on the note of a missing picture. The PDF page opens as a picture over the window: "Page 265 ·
PDF page 278 of 589", previous and next page, zoom, Close / Esc / Back. Nothing moves in the book; playback goes on. The viewer is the one that enlarges figures, with a page source.
**Phone target size:** the chip is small and stands inside tappable text. A tap within the chip's box plus 8 dp opens the
page; the 48 dp way is "See page" in the sheet; TalkBack gets an action "See page 265" on the paragraph.

**Core**
- New port `PdfPageSource { render_page(pdf, page_index, max_side, deadline, cancellation) -> AppResult<EncodedImage> }`,
  use case `GetPageImage { id, page_index, size }`, route `GET /api/documents/{id}/pages/{pageIndex}/image?size=fit|zoom`,
  FFI `page_image`. Only `IsolatedPdfReader` implements it for the apps. **A shell that reads PDFs in process does not offer the
  feature** (answer `PdfReaderMissing`), so a page can never be drawn inside the app.
- Worker: `Job::RenderPage { page_index, max_side, budget_ms }`, answered by one `Image` frame and `Done`. The protocol's `VERSION` goes up;
  app and worker ship together. The size comes from the page box and the limits of `figure_renderer.rs` (2,400 px a side, 5 megapixels), never from what the PDF claims.
  `/Rotate` is respected. The app checks format, side and byte limits as for figures.
- `fit` = the width asked for, at most 1,440 px; `zoom` = up to the limits, asked for only when the person zooms. Budget 20 s,
  then the watchdog ends the worker.
- New error `PageNotFound` (1104, 404) for a page outside the document. Others as for an import, with words of their own:
  "This page could not be drawn safely.", "There isn't enough free memory to show this page."

**Memory and time**
- One worker at a time stays the rule, on both systems. A page asked for during an import waits, up to minutes. After 3 s the viewer says "Lectrice is reading another PDF. The page comes after it." Closing the viewer cancels the job.
- Every page is a new worker that gets the whole PDF. Expected: 0.3–1.5 s for normal files **(target; measure with a 200 MB file)**. If it is
  slower, the next step is one job that draws the page and its neighbours, not a worker that stays alive.
- **The app must not hold the PDF.** `find_original_pdf` reads the whole file (up to 200 MB) into the app; on a phone with a voice loaded that is too much. Add `open_original_pdf` (reader + length); the client copies it to the pipe in blocks.
- Phone: at most one decoded page plus the one being replaced (about 12 MB at 1,440 px); dropped when the viewer closes or the system asks. No page picture is written to disk, so removing a book needs no change.

**Depends:** `worker/protocol.rs`, `server.rs`, `client.rs`; the desktop's `BRIDGE` limit (64 MB) is enough; Android `PdfWorkerService` needs no change (one job per process stays); `FigureViewer`, `PageMarker` (now `user-select: none` text), `ReaderText.kt`, `FigureViewer.kt`; the error registry's mirrors in TS and Kotlin.
**Tests:** a rotated page, a huge page box, page 0 and last + 1, encrypted and damaged files, cancel, a worker that dies, a hostile picture frame; the X1/N9/N12 files must end as an error with the app alive.
**Needs a security review** (user rule).

## 11. Feature 8: bookmarks (both)

**Behaviour (F8 A):** "Bookmark" saves the sentence being read; pressed again, it removes it. Key B; the sheet's button; in the Listen view always visible at the top right. The sentence gets a small mark beside it.
The list stands above the chapters, in book order: first words (or its name) and page; more than 3 on the phone and 5 on the computer fold behind "Show all 12". A press jumps there. Each line has a small menu: "Name…" and "Delete". Delete can be undone for 8 seconds.
**Rules:** one bookmark per sentence; name 1–100 characters, optional; at most 500 per book, then "This book has 500 bookmarks, the most Lectrice keeps." Removing a name brings the first words back.
**Edge cases:** current sentence is a cue ("Code example."): allowed, the list shows the first words of the block. Works without a voice installed. Finished book: the last sentence. Re-clean: §2.3. Removed book: gone with it, back with Undo.
**Core:** `Bookmark { sentence_id, created_at, name: Option<String> }` in `meta.json` (one file, so a re-clean moves place and bookmarks in one atomic write). Small port pair `BookmarkReader` / `BookmarkWriter` beside the document ports. Use cases `ListBookmarks`, `SetBookmark` (add or rename), `DeleteBookmark`.
Routes: `GET /api/documents/{id}/bookmarks`, `PUT` and `DELETE …/bookmarks/{sentenceId}`. FFI: the same three.
`listing` books must not carry them: `DocumentSummary` stays as it is.
**Names** (bookmarks and books) go through one domain function `clean_name`: trim, collapse spaces, drop control and direction-changing characters (the rule of the desktop's computer name), cut to the limit.
**Depends:** `StoredMeta`, `replace`, `CachedLibrary` (pass through), `ChaptersRail`, `ChaptersSheet` in both apps, `ListenView.kt`.
**Tests:** toggle, two on one sentence after a re-clean, limit, a place saved during a re-clean, names with hidden characters.

## 12. Feature 9: finish long exports (desktop)

**Awake:** while at least one export is *running* **and** the computer is on mains power, automatic sleep is held off. Released when none runs (paused, waiting, done, failed), when the cable is pulled (seen within 30 s), and when the app closes. The screen may turn off; closing the lid and "Sleep" still work.
No battery, or power that can't be read = plugged in only if there is **no battery at all**; with a battery and an unknown state, no hold.
The export section says "The computer stays awake until this is done, while it is plugged in."; on battery "On battery the computer may fall asleep. The export goes on when it wakes up."
**Notification:** when an export is done, or stops by itself (disk full, failure), and the window is not focused: "Audiobook ready" / "{book} · 8 h 10 min", with "Open Lectrice". A press brings the window to the front, where the known card waits. Window focused: only the card. Several at once: one each. Never while the app is closed. Notifications off in the system: nothing else changes.

**Ports** (`lectrice-desktop-infra`)
- `SleepInhibitor` exists for the phone helper. `hold()` becomes `hold(reason)`, because its text now says "Making speech for a phone". Two holds may exist at once; each owner releases its own.
- New `PowerSource { state() -> Mains | Battery | Unknown | NoBattery }`: Linux `/sys/class/power_supply`, Windows `GetSystemPowerStatus` (in a small crate like the existing `winmem`, because of `unsafe`).
- New `Notifier { show(notice) }`. The official `tauri-plugin-notification` reports presses on desktop since 2.6.0 (Oct 2026) and names Linux and Windows; on Windows it needs an installed app. Register it from Rust only; give the page no permission.
- New service `src-tauri/src/export_watch.rs`: looks at the jobs (`list_all_exports`) while one is active and owns the hold and the notices.

**To check:** that GNOME and KDE respect the hold (`keepawake` asks both logind and the screen saver); AppImage and a non-installed `.exe` show notices.
**Finding, not in scope:** I found nothing that keeps a Linux desktop awake **while you listen**. If the web view doesn't do it, a book stops when the computer goes to sleep. Try it once with a 5-minute sleep setting (question 2 in §20).
**Depends:** `PhoneHelper::update_sleep`, its `FakeSleep`, `HelperPlatform`, `useExportToasts`, `useExportAvailability`.
**Tests:** with fakes: mains → battery → mains, two exports, pause, quit, engine reload during an export, notice only without focus, no title in logs.

**Also while listening (user 2026-12-23):** the same hold while a book is playing and the computer is plugged in. Switch in
Settings → Reading: "Keep the computer awake while listening", with the line "Only while it is plugged in."; on at first. It ends on
pause, at the end of the book, when the sleep timer stops the voice, when the book or the app closes, when the page's process dies,
and when the switch is turned off. The screen may still turn off. An export's hold does not depend on this switch.

## 13. Feature 10: open PDFs from the file manager, several at once (desktop)

**Ways in:** "Open with Lectrice" (one or many files, app closed or open), several files dropped on the window, several picked in the dialog. All go into **one queue**, one PDF at a time.
**Behaviour (F10 A):** the card says "Reading {file}… · 2 of 5" with "Skip this one" and "Cancel all".
- One file: its book opens when it is ready. Started from the file manager while a book is open: the window comes to the front, the library shows the card, Cancel returns to the book.
- Several: the library lists them as they arrive; none opens by itself. While you are in a book, you stay there; a card says "Adding 5 PDFs" with "Show".
- Files that fail are collected in one message with name and reason; the others go on. A file already in the library counts as done and moves to the top.
- At most 50 files at once: "Lectrice takes 50 files at a time. The first 50 are being added." Not a PDF: named in the message.
- More files during a run join the end; "of 5" grows.

**From outside:** arguments of the first start and of a second start (`tauri_plugin_single_instance` gives them with their folder and drops them today). `src-tauri/src/open_files.rs` (adapter-free logic) accepts only existing regular files after resolving relative names against the caller's folder; no options (`-…`), addresses, folders or devices; size and `%PDF-` header are checked before reading.
The page gets `{ token, name, sizeBytes }` and asks to import a token (command `import_opened_file(token, requestId)`); **it never sees or sends a path**. Tokens live in memory, once each. The import is the core's `ImportPdf`, with the cancel that just landed. No question first: the person chose the app in the file manager.
Paths and names are not logged.

**Installers**
- Linux: `.desktop` with `MimeType=application/pdf` and `Exec=lectrice %F`. Tauri's `fileAssociations` writes both. That offers the app; it doesn't set a default. If it is the only PDF app, the system may still use it by itself.
- AppImage: works only after the user's system has integrated it; say so in the README.
- **Windows: do not use Tauri's `fileAssociations`.** Its NSIS macro (`APP_ASSOCIATE`) writes our name into the default value of `Software\Classes\.pdf` (checked in Tauri's source), so Lectrice could become the default PDF app. Use an installer hook that adds only `Applications\lectrice.exe` (`SupportedTypes`, `shell\open\command`) and `.pdf\OpenWithProgids`, and removes them on uninstall.

**Depends:** `useLibrary.importFile` (ignores a second file today), `LibraryPage.handleDrop` (takes `files[0]`), `DropZone`, `DesktopApp.fileToImport`, first-run screen, `lifecycle::focus_main_window`, quit during an import.
**Tests:** queue logic (skip, cancel all, failure in the middle, added during a run); argument parsing on both systems (spaces, `ü`, `%`, relative, link, folder, missing, FIFO); second start; "nothing left behind" after each cancel.
**Needs a security review.**

## 14. Feature 11: backup of places and settings (both)

**Behaviour (F11 A)**
- Save: a system dialog, name `Lectrice backup 2026-12-23.json`. Text before it: what is in it, and that it shows which books you read.
- Restore: pick a file → Lectrice shows date, kind of device, "5 books are here", "7 books are missing", and a tick "Use the settings from the backup too" (on) → Restore. A report at the end. Nothing is ever deleted.
- A missing book gets its place, bookmarks and name **when its PDF is added later**, on its first import, however it is named.
- Works across devices, both ways.

**File** (JSON, readable, not encrypted)
```json
{ "format": "lectrice-backup", "version": 1, "createdAt": "2026-12-23T18:04:00Z", "app": { "kind": "android", "version": "0.2.0" },
  "settings": { "voiceId": "af_heart", "speedPercent": 110, "readSkipped": false, "readFootnotes": true, "textSize": 19, "theme": "dark", "stepBack": true },
  "books": [ { "id": "<sha-256 of the PDF>", "title": "The Bird Atlas", "customTitle": true, "lastOpenedAt": "…",
      "place": { "sentenceId": 812, "pageIndex": 41, "textHash": "9c1f02ab", "cleanerVersion": 14, "listenedAt": "…" },
      "bookmarks": [ { "sentenceId": 90, "pageIndex": 7, "textHash": "…", "cleanerVersion": 14, "createdAt": "…", "name": "Rule for error texts" } ] } ] }
```
No sentence text and no paths. A title can be the PDF's file name, when the PDF has no title of its own. Never in it: PDFs, audio, exports, voice model, pairing keys, paired phones, computer name, network settings.
Books removed from the library are left out. Places still waiting for their PDF are passed on, so a chain of phones loses nothing.

**Merging, book by book**
- *Match:* the document id (hash of the PDF bytes). Titles are never used to match.
- *Place:* the newer of the two wins (`listenedAt`, else `lastOpenedAt`). Found with `locate` (§2.1) in the document that is here, whatever its cleaner version.
- *Bookmarks:* both sets, one per sentence; a name here wins over a name from the file; over 500, the newest are kept and the report says so.
- *Name:* the file's own name is used only if the book here has none of its own.
- *Settings:* only when ticked. A voice this device doesn't have is stored and used once its model has it (as `voiceToUse` does). Theme "black" shows as dark on the desktop. Sizes round to the nearest step of the device.
- Restoring twice changes nothing the second time.

**Waiting places:** core file `waiting-places.json`, port `WaitingPlaces { all, put, take(id) }`. `ImportPdf::add` looks the id up and puts place, bookmarks and name into the **first** `meta.json` it writes; the entry is deleted after that. A crash in between only leaves an entry for a book that is already here; the next start drops it. Cancelled import: entry stays. The page then opens the book at its place.

The file is not protected by a password: the text beside the button says who could read it, and a forgotten password would lose the places.

**An untrusted file**
- Read at most 10 MB, checked before parsing. At most 5,000 books, 500 bookmarks each. Unknown fields ignored; wrong types refuse the file; a bad book is skipped and counted.
- Ids go through `DocumentId::parse` (64 hex digits) before they touch any path. Names go through `clean_name`. Numbers have ranges; a place past the end is moved by `locate`. Times in the future become now.
- Everything is checked first, then written; per book one atomic write. Nothing in the file can name a file, an address or a program.
- `version` higher than ours: "This backup was made by a newer Lectrice. Update this app first." Other files: "This isn't a Lectrice backup." New errors `BackupInvalid` (4101), `BackupTooNew` (4102).

**Core:** `lectrice-domain/src/backup.rs` (format, checks, merge as pure functions), use cases `MakeBackup(settings) → bytes`, `InspectBackup(bytes) → summary`, `RestoreBackup(bytes, with_settings) → report + settings`. The shells give and take the settings, because they own them.
**Desktop:** commands `backup_save(settings)`, `backup_open()` → token + summary, `backup_restore(token, withSettings)`; dialogs open from Rust, the page sees no path; the file is written user-only (0600) through a temp file. The settings must be written back to page storage and applied at once.
**Phone:** `ACTION_CREATE_DOCUMENT` / `ACTION_OPEN_DOCUMENT`; no new permission; `allowBackup` stays off.
**During a restore:** a book that is open: its place isn't changed under the listener; the report says "The open book kept its place." Imports wait until the restore ends.
**Tests:** round trip; both directions; older and newer cleaner version; twice; PDF added later, renamed, cancelled, crash; every limit; hostile files (deep nesting, 10 MB of `[`, `../` ids, bidi names, NaN, duplicate ids) and a fuzz target like those of `lectrice-link`.
**Needs a security review.**

**Waiting places (user 2026-12-23), both apps:** while restored places wait for their PDF, Settings → Backup shows the line "3 books wait
for their PDF." with the button "Forget". Forget asks first and says what is lost (places, bookmarks and names of those books). Without
waiting places there is no line. Core: `library.count_waiting`, `library.forget_waiting`.

**New phone (user 2026-12-23), Android:** the system's phone-to-phone transfer may carry settings, places, bookmarks and titles only: no PDFs,
book text, audio, models, logs or pairing data, and nothing goes to a cloud backup. Android's rules name folders, not single files in
each book's folder, so the app keeps one small backup file (the format of §14) in a folder of its own, and only that folder is
allowed. On the first start on the new phone it is restored once, as untrusted input like any backup; its books wait for their PDF.

## 15. Features 12 and 15

### Feature 12: more keys (desktop, and the web page)

| Key | Does |
|---|---|
| Space · ← → | play or pause · sentence (as today) |
| Shift + ← → | paragraph (block); ← first goes to the start of this one |
| Ctrl + ← → | chapter; ← first goes to the start of this one (the phone's section rule, on chapters) |
| Alt + ← | back after a jump |
| S · F | slower · faster by 0.05; holding the key goes on; the new speed is announced |
| B · C · Ctrl F | bookmark · chapters · find |
| Ctrl + · Ctrl − · Ctrl 0 | text size (desktop shell only) |
| Ctrl , · ? · Esc | settings · this list · close |

- **Alt + ← must be caught even when there is nothing to go back to:** in WebView2 it means "previous page" and would leave the book **(to check in both web views)**.
- Letters, not `[ ]` or `< >`: those need AltGr on many keyboards. Matched by the letter typed (`event.key`).
- Keys with one character get a switch in Settings → Keys (the accessibility rule WCAG 2.1.4: speech control types letters by mistake). Off = Space, arrows and Ctrl/Alt keys only.
- As today: nothing in text fields, in `data-own-keys` panels (C, Esc, Ctrl F work there), under a modal, or for keys of a screen reader (it takes them first).
- One table `config/shortcuts.ts` feeds the handler **and** the list (F12 A: Settings → Keys; `?` opens it). The list leaves the About page, and the long line at the bottom of the panel goes.

**Depends:** `useReaderShortcuts`, `useSettingsShortcut`, `AboutTab`, `SettingsDialog` (tabs become Reading, Voice model, Phone, Backup, Keys, About), `ChaptersRail.handleKeyDown`. **Tests:** the table against fake key events, each modifier, repeats, fields, modal, switch off.

### Feature 15: rename a book (both)
**Behaviour (F15 A):** "Rename…" in the book's menu (phone: hold a book). 1–200 characters, `clean_name`. Empty is not allowed; "Use the PDF's own name" removes the own name. Two books may have the same name.
**Where it shows:** library, reader, chapter list, lock screen, notifications, media keys, questions and messages about the book, backup, **new exports** (title tag, suggested file name).
**Exports:** an export that isn't finished takes the new name when it is put together (its record is updated on rename). A finished file keeps its name, inside and outside: Lectrice doesn't rewrite files that may already be elsewhere. M4B files are linked to books by id, so playing from an audiobook keeps working.
**Core:** `customTitle` in `meta.json`; use case `RenameDocument`; route `PUT /api/documents/{id}/title` with `{ title: string | null }`; FFI `rename_document`. `FsDocumentRepository` puts the own name over `title` in `find`, `find_summary` and `list_recent`, so exports, player and phone need no change. `DocumentSummary` gets `pdfTitle` for "Use the PDF's own name".
**Careful:** `document.json` must keep the PDF's title. A document read with `find` (own name inside) must never be saved again as it is; the only read-change-write today (`add_images`) reads the raw file, and `replace` builds a new document, so both are safe. Add a test that a rename survives re-clean and `add_images`, and that `document.json` never contains the own name.
**Depends:** `CachedLibrary` (forget the entry on rename), `ExportJobs` (new `rename_document`), `RecentDocumentList` (`RemoveButton` → menu), `BookRemoval` texts; phone: cover initials and colour come from the title and are computed on the fly, the player holds an opened `Document` and must be told (new `PlaybackController.retitle`).

## 16. How they are tested

- **Shared cases:** one JSON file per pure rule in `lectrice/shared-cases/` (jump history, step back, sleep timer, speed grid), run by `node --test` and by the Android JVM tests (path from the core checkout; the test fails, not skips, when the file is missing).
- **Core:** unit tests per rule; use cases with the existing fakes; route tests; `meta.json` of v0.4.0 loads and is written back whole.
- **Whole path:** place, bookmarks and own name survive a raised `CLEANER_VERSION`, tested with a generated PDF.
- **Every step:** existing gates (fmt, clippy, tests, `tsc`, Oxlint, contrast tests), 200 % font and both themes on every changed screen.
- **Invented texts only.**

## 17. For feature 13 later (say a word differently)

- Place anchors, bookmarks, backup and search use the **shown** text. If the spoken text changes with a word list, none of them breaks. The audiobook map hashes the *spoken* text: a word list must be applied after that hash (inside the speech request), or every old export stops matching.
- The audio cache key has no room for a word list yet; it will need a revision, as `SpeechEngine::revision` has.
- The backup ignores fields it doesn't know, so a list can be added in version 1. The "Read aloud" group of the panel is its natural place.

## 18. Draft rules for the black-box tester (numbered as in the rules the tester has)

Changed rules
- **R3.2** add: *One exception: R10.6.*
- **R3.3** Speeds go from 0.75× to 2× in steps of 0.05. A change applies at once and does not change the pitch.
- **R6.1** add: *A book can be renamed (R10.15).*

New: **10. Comfort** (in builds that have them)
- R10.1 After a move of more than 5 sentences by a press on text, a chapter, the slider, a search result or a bookmark, "Back to p. N" shows for about 10 seconds and returns to the place before. Several moves in a row lead back to where the listening was. Single steps don't show it.
- R10.2 The last speed is used for every book, also after a restart. A speed saved by an older version stays the same.
- R10.3 Desktop: 7 text sizes, the largest twice the default; theme System, Light, Dark. Nothing is cut off or covered at any size. Both are kept after a restart, with no flash of the other theme at the start.
- R10.4 Desktop: the sleep timer stops at the end of a sentence with a fade, within one sentence after the time. Paused time doesn't count. "End of chapter" stops before the next chapter's first sentence.
- R10.5 Search finds every place of a word in the shown text, in book order, with the right page. Capital letters and accents don't matter. Typing stays smooth in the largest test book. The words never appear in a log.
- R10.6 After a pause of 5 minutes or more, Play starts one or two sentences earlier, also after a restart and from the lock screen. Not after a shorter pause, not after moving, not over a chapter start, not with the switch off.
- R10.7 A press on a page number shows that page of the PDF, the right one and right side up. A hostile PDF ends in a message, never in a crash. Closing returns to the same place; playback was not interrupted.
- R10.8 A bookmark stands for one sentence, shows its page and first words or its name, and still points to the same sentence after an app update that cleans the book again.
- R10.9 Desktop: during an export on mains power the computer doesn't fall asleep by itself; on battery it may; closing the lid always works. When the export ends and the window is not in front, one system notification comes.
- R10.10 Desktop: "Open with Lectrice" opens a PDF with the app closed or open. Several files are added one after the other; a bad one is named and doesn't stop the rest. Installing Lectrice never changes the default PDF app.
- R10.11 A backup holds places, bookmarks, names and settings; no PDFs, no book text, no pairing data. After a restore each book continues at its place, also a book whose PDF is added later under another name. A changed or foreign file is refused or its bad parts are left out; nothing is lost or deleted. Restoring twice is the same as once.
- R10.12 Desktop: every key of the list does what it says and none works while typing in a field. With the switch off, single letters do nothing.
- R10.14 Between the six known speeds, every step of 0.05 can be set, shown and exported (phone). The file's length matches the speed within 1 %.
- R10.15 A new name shows in the library, player, lock screen, new exports and backup, and stays after a re-clean. "Use the PDF's own name" brings the old one back. Finished files keep their name.

Tester's tools for this: system clock or a 5-minute wait (R10.6); a laptop with a 5-minute sleep setting, plugged and unplugged (R10.9); hand-edited backups (R10.11); `library/<id>/meta.json` before and after; `ffprobe` for lengths and titles; a build with a raised cleaner version, which the build agent must supply.

## 19. Build order

Sizes: S = a few files, M = a screen part or several layers, L = many parts together. Every step ends green and is one or a few commits.

**Before the start:** the running work (remembered voice, Cancel, first-run cards) is committed in all three worktrees, and the user has picked the screens. Each picked screen gets a build brief first.

| Step | What | Where | Size | Needs |
|---|---|---|---|---|
| **C1** | Places: anchors, `listenedAt`, own name, `clean_name`, new `meta.json` fields, rename reaches unfinished exports; the two new reader methods `find_shared` and `open_original_pdf`, so C3 and C4 don't touch the repository | core: domain, app, infra, one route file | M | – |
| **C2** | Bookmarks | core | S | C1 |
| **C3** | Search | core: `search.rs`, `documents/search.rs` | M | C1 (last part) |
| **C4** | Page picture from the PDF worker | core: `infra/src/pdf/*`, `lectrice-pdf-worker`, one use case | M | C1 (use case only) |
| **C5** | Speed grid for exports, Sonic tests | core: `domain/export.rs`, tests | S | – |
| **C6** | Backup and waiting places, fuzz target | core | M–L | C1, C2 |
| **W1** | Ground work, nothing new to see: `moveTo(kind)`, playback hook split up, panel grouped with places for new parts (P) | page: `usePlayback`, `ReaderScreen`, `PlayerPopover` | M | – |
| **W2** | Speed (2, 14), text size and theme (3), Settings → Reading | page | M | W1, C5 |
| **W3** | Back after a jump (1), step back (6) | page | M | W1, C1 |
| **W4** | Sleep timer (4) | page | S | W1 |
| **W5** | One panel for find, bookmarks, chapters (5, 8) | page: `ChaptersPanel/*` | M–L | C2, C3, W3 |
| **W6** | Page viewer (7) | page: `FigureView/*`, `PageMarker` | S–M | C4 |
| **W7** | Rename and book menu (15) | page: `RecentDocumentList`, desktop dialogs | S | C1 |
| **W8** | Import queue and card (10, page part) | page: `useLibrary`, `DropZone` | M | – |
| **W9** | Keys and their list (12) | page | S | W2–W5 |
| **D1** | Awake and notification (9) | desktop: `platform/*`, `export_watch.rs` | M | – |
| **D2** | Files from outside, second start, installers (10) | desktop: `open_files.rs`, `lib.rs`, installer files | M | W8 |
| **D3** | Backup dialogs and commands (11) + page part | desktop, page Settings | M | C6 |
| **A1** | Speed as a value, one for all books (2, 14), new controls | phone: `Playback.kt`, settings store, speed controls | M | C5 |
| **A2** | Bindings and repositories for C1–C6 | phone: `lectrice-ffi`, `core:data` | M | C1–C6 (in parts) |
| **A3** | Grouped sheet (P), back (1), step back incl. lock screen (6) | phone: controller, `PlayerSheet`, `Pill` | M | A1, A2 |
| **A4** | Find and bookmarks (5, 8) | phone: `ChaptersSheet`, `ListenView` | M | A2, A3 |
| **A5** | Page viewer (7) | phone: `FigureViewer`, `ReaderText` | M | A2 |
| **A6** | Rename, backup (15, 11) | phone: library, settings | M | A2 |
| **T** | Security reviews of 7, 10, 11; black-box test of §18; fixes; re-test | all | L | all |

**At the same time, without touching the same files**
1. C1 · C4 (worker part) · C5 · W1 · W8 · D1
2. C2 · C3 · C4 (use case) · W2 · W4 (after W2 if both need the panel) · W6 · W7 · A1
3. C6 · W3 · D2 · A2
4. W5 · D3 · A3 · A5
5. W9 · A4 · A6, then T

Shared spots that only one step at a time may change: `services.rs`, `ports.rs`, `routes/mod.rs`, `error.rs` (core); `ReaderScreen.tsx`, `usePlayback.ts`, `SettingsDialog.tsx` (page); `lib.rs`, `composition/` (desktop); `ReaderViewModel.kt`, `Media3PlaybackController.kt`, `api.rs` (phone). Parallel steps prepare their part and add the one line there when they are merged, in the order above.
Builds are heavy and memory is short: parallel **writing**, but one Rust or Gradle build at a time (the existing lock).
**If it must be shorter:** 1, 2, 3, 4, 14 on the desktop (C1, C5, W1–W4) already make a good release; nothing later depends on shipping order.

## 20. Risks, and questions for the user

| Risk | What we do |
|---|---|
| `usePlayback` and `Media3PlaybackController` carry six of the features | W1 and `moveTo` first, without visible change; case tables before the features |
| `meta.json` gets more to lose | one locked, atomic write as today; tests with old files; no second file for bookmarks |
| Page drawing slow or short of memory on old phones | measured in C4 before the screens are built; streaming; one page at a time |
| Windows installer makes itself the default PDF app | own registry entries, checked on the user's PC after install and uninstall |
| Notifications and sleep differ between Linux desktops | adapters behind ports; the app works the same without them |
| Old app version after a new one | fields and finer speeds are lost there; in the release notes |
| Six Settings pages are a lot for a small app | Backup and Keys could later move into one page |

**Only the user can answer**
1. Which screens? (`design/2026-12-23-quality-of-life-options.html`; "all recommended" is enough.)
2. May Lectrice also keep the computer awake **while you listen** (plugged in or not)? It isn't one of the 14 features; without it a Linux computer may fall asleep in the middle of a book. My advice: yes while plugged in, if the test shows that it happens.
