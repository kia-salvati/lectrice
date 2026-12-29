# 11 · Settings (and the voice model page)

Status: **decided**.

## 1. Goal

One plain screen for everything that isn't changed while listening: voice, speed and pauses for all books, listening behaviour, the two
lock-screen switches, the look of the page, the installed voice models, storage, battery and "about". Every change applies
at once (no Save button), and the book that is heard reads on.

## 2. User flow

1. Library → ⚙ (top right) → Settings (pushed screen, predictive back to the Library).
2. Rows act in place (switches, choices, A− and A+) or open a small sheet (voice, speed, pauses, read ahead) or a pushed
   page (Words, Voice model, Storage, Computer helper, Open-source licenses).
3. Voice model → T2: see the three models; download another one, or import it from a file; "Use this" to switch; "Delete" one that isn't in
   use (with a confirm dialog, T2c).
4. Back returns to the Library. A press on the small player opens the heard book above Settings; Back then leads to Settings.

## 3. Rules & logic

### 3.1 Rows (T1, T1b; rows 48 dp; section headers `label` 600 `accent`, padding 24 16 8)

| Section | Row | Control | Values / default | Effect |
|---|---|---|---|---|
| Listening | Default voice / "Heart · US · female" | › opens the voice sheet (file 16) | `af_heart` | the voice for every book; the same setting as the player's Voice (file 16) |
| | Speed / "1× · for all books" | › opens a sheet with the speed control (file 16 §3.3) | 1× | the speed of every book, at once |
| | Pauses / "Natural · between sentences and titles" | › opens a sheet: Short / Natural / Long, each to be heard first (§3.3) | Natural | how long it is quiet between what is read, from the next sentence on (file 16 §3.6) |
| | Step back after a long pause / "After 5 minutes, Play starts a sentence earlier" | switch | on | file 13 §3.1 |
| | Read code & tables aloud | switch | off | global; same value as the player sheet's switch |
| | Read footnotes aloud | switch | off | the same |
| | Words from Lectrice / "How short forms, numbers and signs are read" | › opens the page "Words" (§3.4) | all on | file 16 §3.7 |
| | Read ahead / "10 min of listening" | › opens a sheet: 5 / 10 / 20 min | 10 | `set_read_ahead_minutes` (core C14), file 08 |
| | Sentence on the lock screen / "Shows what's being read. Off: the section title." | switch | **on** | media metadata, file 09 §3.3 |
| | Listen view over the lock screen / "Keeps the Listen view up when the screen turns off while it's open." | switch | **off** | file 06 §3.6 |
| Reading | the look of the page: ready pages, text size, paper, "Change one thing", "Quiet the other paragraphs", "Keep the screen on" | the same controls as in "The page" + a live preview line "The quick reader turns the page." | Usual, 100 %, System, off, off | file 04 §3.8; at once, the paper in the whole app |
| Voice model | "Fast · 169 MB · in use" / "Kokoro 82M v1.0 · Lectrice build, runs partly in 8-bit" | › T2 | — | |
| Storage | **new** "Storage" / "1.2 GB used · 23.4 GB free" | › pushes the **Storage screen** (T3, file 20) | — | models, books (each with "Clear this book's audio" and "Remove from library"), audio cache + "Clear audio cache", exported audiobooks (open, share, save, delete), "Delete all Lectrice data". Replaces T1b's three storage rows (audio cache, library, exported audiobooks) |
| Backup | "Save a backup…" / "Places, bookmarks with their notes, names and settings. No PDFs." and that the file shows which books you read, and your notes | › the system's dialog for a new file | — | the settings in it: voice, speed, **pauses,** what is read aloud, **the switched words,** step back, text size, **the look of the page** and "Keep the screen on". Not in it: the voice model, read ahead, the two lock-screen switches |
| | "Restore…" / "From a file made by Lectrice on any device" | › the system's picker, then a question, with "Use the settings from the backup too" | — | file 13 §5 |
| | "3 books wait for their PDF.", only when there are some | "Forget" | — | the places, notes and names that wait are deleted, after a question |
| Computer helper | "Computer helper" / "Off", or the computer's name and state | › file 24 §11.1 | off | |
| Battery | Keep exports running / "Allow unrestricted battery use" | › opens the system page (file 17) | — | |
| About | "Version 0.1.0 · core 0.2.0" | — | `BuildConfig.VERSION_NAME` + `core_version()` | file 18 |
| | Open-source licenses | › | — | file 18 |
| | Source code on GitHub | › | — | opens the repo URL in the browser |

- The Storage row's numbers: total = `StorageStats` for our package, free = `getAllocatableBytes` (file 20 §3.7). The same
  screen opens from Android's Settings → Apps → Lectrice → Storage → "Clear storage" (`manageSpaceActivity`, file 20 §3.3).
- Every value is stored in DataStore; the ViewModel exposes it as `StateFlow`; the reader and player read the same flows.
- **The voice reads on** in Settings and on all its pages, with the small player at the bottom (file 25 §3.5). Another voice, other pauses,
  a switched word or another choice of what is read aloud is heard from the next sentence on, the speed at once. A footnote that is just
  being heard is broken off when footnotes are switched off. A sample lets the book wait (file 16 §3.2).

### 3.2 Voice model page (T2, T2b, T2c)

- Three cards (S2's cards with state): Fast, Full quality, Small (file 01 §3.1). Under them "Import from a file…".

| Model state | Card line | Buttons |
|---|---|---|
| Installed, in use | "Installed · in use" (`okFg`) | none |
| Installed, not in use | "Installed" | secondary "Use this" · text "Delete (169 MB)" (`errFg`) |
| Not installed | "Not installed" | secondary "Download 140 MB" (runs file 01's download; the card shows its progress) |
| Downloading | progress bar + "133 MB of 350 MB · 38 %" | text "Pause" / "Resume", "Cancel" |

- **Use this:** sets the model in use. Nothing is paused: the sentence that is heard ends in the old voice, then comes the new one, after
  "Preparing audio…". One that can't be loaded gives way to the one before, and the card shows that again (file 16 §3.5). Cache keys
  differ per model (C11), so the new one makes its own clips.
- A download or an import of another model doesn't touch the one in use.
- **Delete:** only for a model that is **not in use**, after the confirm dialog (T2c): "Delete the {name} model?" / "You can download it
  again later." / "Cancel" · "Delete" → delete `filesDir/models/<model id>/`. **Not built:** a refusal while an unfinished export uses
  it. Such an export pauses and says that its voice can't be loaded (file 10).
- The model in use can't be deleted (no button). To remove all models: Settings → Storage → "Delete all Lectrice data"
  (Android's "Clear storage" now opens that screen, file 20 §3.3).
- The card notes (speed per phone) follow file 01 §3.8.

### 3.3 Sheets used by rows

- Default voice: the grouped voice list of file 16, with samples; tap = set, sheet closes.
- Speed: − and + keep the sheet open; one of the six known speeds = set, sheet closes.
- **Pauses:** under the title "Between sentences, paragraphs and titles."; then three radio rows, each with a 48 dp speaker button:

  | Row | Under it |
  |---|---|
  | Short | "As in earlier versions" |
  | Natural | "Like a person who reads to you" |
  | Long | "More time to take it in" |

  Tap = set, sheet closes. **The speaker plays a sample with the pauses of its row** (file 16 §3.2) and chooses nothing; a second press
  ends it. TalkBack: "Hear Short", "Making a sample of Short", "Playing a sample of Short", and "stop" as what a press does then. The
  sheet scrolls where large letters leave no room. A sample that fails says nothing, as with the voices.
- Read ahead: three radio rows "5 min of listening", "10 min of listening", "20 min of listening"; tap = set, sheet
  closes.
- TalkBack says which row of a sheet is chosen.

### 3.4 The page "Words"

Settings → Listening → **"Words from Lectrice"** opens it. What the list is and what it does to the reading: file 16 §3.7.

- Title "Words". One section, **"Words from Lectrice"**, with "These are read in other words than they are written. The page always shows
  the text of the book. A switch counts from the next sentence on, in every book and in new audiobooks."
- **One row for each entry,** in the order of the core: its name ("Kings, queens and popes"), one sentence that explains it, one or two
  examples one below the other ("Henry VIII → Henry the Eighth"), and a switch. Over the examples stands "For example:" when the entry
  is a rule; without it the entry is just these words. TalkBack reads an example as "Henry VIII is read as Henry the Eighth."
- **A switch shows at once.** If it can't be kept, it goes back and says so below its entry: "This couldn’t be changed. Try again.", or
  "This couldn’t be changed. Your phone is out of space. Free up space and try again." The line goes with the next press on a switch, or
  when the page is left.
- What was pressed is kept also when the page is left at once.
- **The list is read anew** each time the page is opened, and after a backup was restored with its settings: that can have switched some.
- No voice model is needed for it.
- **The user's own words** will be a section of their own above this one. **Not built.**

## 4. States

| State | What shows |
|---|---|
| Loading | rows show at once from DataStore; the Storage row's numbers fill in when ready (≤ 300 ms; "…" before). "Words": "…" until the list is there |
| Error | storage numbers failing → the rows show "—"; logged. "Words": "The list couldn’t be read." + "Try again"; a list that was read before stays |
| Offline | "Source code on GitHub" still opens the browser (which shows its own offline page) |
| Download running | T2's card shows progress |
| 200 % font | rows wrap; A− and A+ stay 48 dp, and their letters don't grow |

## 5. Edge cases

- **Another paper while a sheet is open:** the sheet recolours in place.
- **Text size changed while the reader is in the back stack:** re-lays out on return, keeping the current sentence's
  position (file 04).
- **Read ahead changed while playing:** applies from the next sentence (no audio interruption).
- **Pauses or words changed while an export is made:** it keeps those it was started with (file 10 §3.2).
- **The heard book plays from its audiobook file:** other pauses and switched words change nothing in it.
- **An entry is switched on and off quickly:** the last press counts.
- **"Use this" while an export runs on the old model:** the export keeps its own model. While somebody listens it waits, and it goes on
  when the listening stops (file 10 §3.6).
- **Storage changes while Settings is open** (a book removed on T3, a cache clear): the Storage row recomputes on return.
- **All models deleted by hand (file manager can't; only `adb`):** the app treats it as not installed (L5).

## 6. Where it lives

| Piece | Module |
|---|---|
| `SettingsScreen`, `ModelPage` (T2), row components, `SettingsViewModel`, `ModelPageViewModel` | `feature:settings` |
| `WordsScreen`, `WordsViewModel`; the switches that are on their way to the core: `LectriceWords`, one for the whole app | `feature:settings`; `CorrectionRepository` in `core:model` / `core:data` |
| `SettingsStore` interface (flows + setters) | `core:model`; DataStore implementation in `core:data` |
| `ModelInstaller` | file 01 |
| Storage screen | file 20 (`StorageScreen` in this module) |
| Core | `storage_usage` (C15), `set_read_ahead_minutes` (C14), `reload_engine`, `core_version`, `list_corrections`, `switch_correction` (C56); the Storage screen's calls are listed in file 20 |

## 7. Data and persistence

Preferences, one value each: the voice, the speed, the pauses, what is read aloud, step back, read ahead, the two lock-screen switches,
text size and the look of the page (`theme` stays beside `paper` for older versions), "Keep the screen on", the model in use; plus the
hint flags and what other files keep for each book. The preferences file itself is never backed up; what goes into a backup is in §3.1,
what goes to a new phone in file 17 §3.7. The switched words are kept by the core (`corrections.json` beside the library).

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Rows as in the approved T1 (incl. the two lock-screen switches after "Read ahead") | user (approved v2) | 2026-10-23 |
| Theme System · Light · Dark · Black; System uses dark, not black; since 2026-12-25 seven papers | design + Opus | 2026-10-23 / 24 |
| ~~Defaults apply to new books; each book remembers its own voice and speed~~ → one voice and one speed for all books | user | 2026-12-22 / 23 |
| Pauses in a sheet, each row with its own sample (the computer has one "Hear it") | Opus | 2026-12-28 |
| "Words from Lectrice" as a page of its own, each entry with examples and a switch; the user's own words later above it | user (list, switch, order) + Opus (page) | 2026-12-25 / 28 |
| ~~"Exported audiobooks" storage row + delete~~ → one "Storage" row opening the Storage screen (file 20), which also lists and deletes exports | user (storage visible) + Opus | 2026-10-24 |
| An in-use bundle can't be deleted; a bundle used by an unfinished export can't be deleted (the second part isn't built) | Opus | 2026-10-24 |

## 9. Done when

- [ ] Every row of §3.1 changes its value at once and survives an app restart.
- [ ] Paper "Black" turns every screen true black (L1-black, R1-black, R13-black match).
- [ ] A+ and A− re-lay out the reader, keeping the current sentence in view.
- [ ] T2: download another model, "Use this" while playing: the sentence ends in the old voice, the next one comes from the new
      model; delete the unused one with the dialog.
- [ ] The Storage row shows the total and free space and opens T3 (its own checks are in file 20 §9).
- [ ] Pauses: the three samples differ by ear; the speaker chooses nothing; the second press ends the sample, and a book that was read
      goes on, also after Home.
- [ ] Words: each switch holds after a restart; with a full phone it goes back and says why; after a restore with settings the page shows
      the switches of the backup.
- [ ] TalkBack reads every row's title, value and control state, in the sheets which row is chosen, and the examples as sentences.

## 10. Design screens

T1, T1b (its storage rows are superseded by the single Storage row), T2, T2b, T2c. **New, needs a design pass (Opus brief
→ Fable):** the Storage row in T1b and the Storage screen T3–T3d (file 20).
