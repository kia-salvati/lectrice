# Lectrice: a player on every screen, a comfortable page and natural pauses, plan (2026-12-25)

Builds `docs/2026-12-25-player-page-pauses-spec.md` (the spec; § means a section there). Core and page 0.6.0 → desktop 0.4.0 and Android 0.3.0.

## 0. Rules for every package
1. **Prove, then list, then change.** For a fault: a test that fails because of this code and nothing else. Then every place that depends on the code. The same rule there: change them together. Another rule there: separate the code first, so it can't change along.
2. Every package ends green: `cargo fmt`, clippy, tests; `tsc`, Oxlint, `node --test`; Gradle unit tests and lint. New screens are looked at with 200 % letters, in Light, Dark and one strong paper.
3. A rule that page and phone share gets a case file in `shared-cases/`; both run it, and the test fails when the file is missing.
4. Invented texts and PDFs only. No title, file name, search word or sentence in a log.
5. Screens follow the options marked A. What the pictures don't show is in the spec; a gap is reported, not invented.
6. One heavy build at a time. Writing can go on in parallel, each package on its own branch.
7. Old behaviour has its test before it is moved.

Size: S a few files, M a part or several layers, L many parts. Effort: **xhigh** hardest (races, two processes, security), **high** other hard code, **usual** the rest.

## 1. All packages

| Id | What | Where | Size | Effort | Needs |
|---|---|---|---|---|---|
| **C1** | Pauses and neutral clips | core | M–L | xhigh | – |
| **C2** | Small core parts: reading length, book finder, backup fields, several open books, voice facts without the engine, `serde` | core | M | high | – |
| **C3** | The spoken text as a step | core | S–M | high | C1 |
| **C4** | Common corrections (question 1; can be left out) | core | M | xhigh | C3 |
| **W1** | Player above the pages, nothing new to see | page | L | **xhigh** | – |
| **W2** | Small player, another book, messages, errors, end of a book | page | L | high | W1 |
| **W3** | Find that only looks, double-click | page | M | high | W2 |
| **W4** | Library: list that plays, Open PDF…, drop, Ctrl O, Ctrl F | page | M | high | C2, W2 |
| **W5** | Page look: papers, letters, Aa, quiet | page | L | high | C2 (backup part) |
| **W6** | ⋯ panel: done at, volume, sleep, voices, pauses setting | page | M | high | C1, W2 |
| **D1** | The voice in its own process | desktop | L | **xhigh** | C2 only for its last step |
| **D2** | Desktop shell: notes at closing, backup of two books, font licences, "nothing works" window, pin of the core | desktop, a few page files | M | high | D1, W2, W5 |
| **D3** | Windows built and tested on GitHub | desktop | L | high | question 3; last part D1 |
| **A1** | Column width | phone | S | usual | – |
| **A2** | The five phone faults | phone | M | high | – |
| **A3** | Two books, small player, messages, find that only looks | phone | L | **xhigh** | A2 |
| **A4** | Page look, pinch, screen on | phone | L | high | A1; its backup part C2 |
| **A5** | New core, pauses setting, time left, backup | phone | M | high | C1–C3, A3, A4 |
| **A6** | Unsigned build on GitHub, signing here | phone | M | high | question 3 |
| **T1** | Security look | all | M | xhigh | all |
| **T2** | Black-box test of §10, fixes, test again | all | L | high | T1 |
| **T3** | Last review of design, code and the fixes | all | M | xhigh | T2 |
| **R** | Release files and notes | all | M | high | T3 |

## 2. Order, and what can run at the same time

| Round | At the same time | Why they don't meet |
|---|---|---|
| **1** | **C1** · **C2** · **W1** · **D1** (steps 1–4) · **A1 then A4** · **A2** | C1 owns `speech/*`, `exports/*`, `routes/audio.rs`; C2 owns `storage/*`, `backup*`, `routes/documents.rs`. W1 owns `hooks/usePlayback*`, `ReaderScreen`, `App`, `DesktopApp`. A4 owns `ReaderText.kt`, theme, type; A2 owns `core:playback`, `EngineHost`, `ImportQueue` |
| **2** | **C3** · **W2** · **W5** · **A3** · **D3** and **A6** (as soon as question 3 is answered) | W5 owns `styles/*`, `ReadingView.module.css`, `appearance.ts`, the Aa panel; its one line in `ReaderStrip` and `ReaderPage` comes after W2 |
| **3** | **C4** · **W3 then W4** · **W6** · D1 step 5 | W6 owns `PlayerPopover/*`, `SleepPicker`, `VoicePicker`; W3 `ChaptersPanel/*`, `ReadingView.tsx`; W4 `LibraryPage`, `RecentDocumentList`, `DropZone` |
| | *Core and page 0.6.0 are fixed here; only faults after this* | |
| **4** | **D2** · **A5** | different repositories |
| **5** | **T1 → T2 → T3 → R** | one after the other |

**Files that only one package at a time may touch:** `lectrice-domain/src/lib.rs`, `ports.rs`, `services.rs`, `routes/mod.rs` (core); `ReaderScreen.tsx`, `DesktopApp.tsx`, `config/shortcuts.ts`, `hooks/settings.ts`, `ReadingTab.tsx` (page); `composition/mod.rs`, `tauri.*.conf.json` (desktop);
`Media3PlaybackController.kt`, `ReaderViewModel.kt`, `ReaderScreen.kt`, `Settings.kt`, `MainActivity.kt` (phone). A parallel package prepares its part and adds its lines there when it is merged, in the order of the table.
A4 needs a few lines in `ReaderScreen.kt` that A3 also changes: A4 is merged first.

**First, whatever else happens:** W1 with its listening test on Ubuntu 22.04. Most of the version stands on it.
**If it must be shorter:** leave out C4, then W4's book finder, then A4's pinch. C1 with A5 and W6 make a good release alone, W5 and A4, too.

## 3. Core

### C1 Pauses and neutral clips
**Goal:** §3. The same quiet in player, export, phone and with the helper, from one rule.
**Files:** new `lectrice-domain/src/pauses.rs` (`PauseStyle`, `pause_after`, milliseconds) and `quiet.rs` (trim, shorten, limit; 10 ms windows, level 0.01). `lectrice-infra/src/speech/kokoro.rs` (1.0 in the request, trim). A small port `ClipFinisher` with a WAV adapter in `speech/wav.rs`. `lectrice-app/src/speech/{speak_sentence,voice_sample,read_ahead_plan}.rs`,
`exports/{run,plan,estimate,jobs,start_audio_export}.rs`, `lectrice-domain/src/export.rs` (setting in the record; missing = Short). `lectrice-api/src/routes/{audio,voices,exports}.rs`, `app.rs` (`expose_headers`). `shared-cases/pauses.json`, `time-left.json`.
**Must not change:** `KokoroSpeechEngine::REVISION`, `AudioKey`, file names of exports, the map's text hash, the bytes in the cache (no pause in them).
**Dependents checked:** all that make or read clips: listening, read-ahead, prepare, export, voice sample, helper fill and its computer side (`phone_helper/engines.rs`), the desktop's smoke test, the phone's `AudiobookSlicer` (cuts from one mark to the next, so the pause goes with the sentence before). `max_clip_samples` still has room for the longer commas (test).
The export's `TargetKey` stays: an unfinished export for the same file goes on with its own setting, as it does for "read aloud". `source_samples` must count the pauses, or chapter marks drift.
**Tests:** case tables; shaped clips for invented wave forms (all quiet, no quiet, one click); Short against sherpa-onnx's own rule on 12 sentences, length within 0.1 s; export: sum of marks and pauses = length, chapters, 0.75× and 2×, a range, a record from 0.5.1 that goes on; an old cached clip plus pause; a silent sentence adds none; an old client without the parameter.
**Measure:** characters per second anew, and the growth of three long invented texts.
**Done when:** the quiet in a recorded export and in recorded listening matches §3.2 within 0.1 s, and a phone of 0.2.x still gets clips from this core.

### C2 Small core parts
**Goal and files:** (a) `reading_length.rs`, stored beside the book, `DocumentSummary`, `GetDocumentSummary` fills it in once for old books; (b) `POST /api/documents/find`, with the folding of `search.rs`; (c) `BackupSettings.page` and `.pauses`, `checked()`; (d) `RestoreBackupArgs.open_books`; (e) list of voices, revision and sample rate without the feature `kokoro`, so the desktop app can be
built without the speech library; (f) newer `serde`.
**Must not change:** `meta.json` and `place.json` still load both ways (the length goes into a file of its own, as saving a place writes `meta.json`); backup version 1; the phone transfer, which uses the same file.
**Dependents checked:** `StoredMeta::into_summary`, the fakes in `lectrice-app`, the page's mock, the phone's `Mappers.kt` and `backup.rs`, salvage of damaged books, removal (the new file goes with the folder).
**Tests:** a book saved by 0.5.1; damaged length file = made anew; length after a re-clean; time left against a full count within 1 %; a new backup read by a build of tag 0.5.1 (by hand, noted); every value outside the lists; a finder query never in the log.
**Done when:** a list of 100 books is answered as fast as before within 10 ms, and the desktop app compiles without `kokoro`.

### C3 The spoken text as a step
**Goal:** `spoken.rs`: `spoken_form(sentence) -> SpokenForm { text, pieces }`, pieces = which shown part each spoken part comes from. Today's text comes out unchanged.
**Files:** that one, and the five places of §7. **Must not change:** what is heard (byte for byte), `spoken_text()` for hashes, search and places.
**Tests:** for the whole test library: old text = new text at all five places; a search in the code (a test) that nobody else hands `spoken_text()` to a `SpeechRequest`; pieces cover the text without gaps; map hash unchanged.
**Done when:** a changed step is heard in player, read-ahead, prepare, helper and export alike (test with a fake correction).

### C4 Common corrections (question 1)
**Decided on 2026-12-26:** a list that people can see, "Words from Lectrice", with a switch for each entry; the shape is in the contract, §7. Old sound isn't played after all: the clips of changed sentences have names of their own (contract, §6).

**Goal:** few and safe: money with "million" or "billion", Roman numerals after a name of a ruler or after Chapter, Part, Volume, "St." as Street or Saint, "Dr.", "No." before a number, "<" and ">".
**Files:** `spoken.rs` or a folder of rules beside it. **Must not change:** anything in a list of invented sentences that look alike ("I am", "World War I", "MIX", "St. Louis", "No. That's wrong."). When in doubt, a rule leaves the text alone.
**Note:** clips already in the cache keep the old reading until they go; accepted, at most an hour of a book. The helper gets the corrected text, so an old computer works, too.
**Tests:** a table per rule, twice = once, comparison of the whole library before and after with every difference read by a person, ear test of 20 sentences. **Done when:** no difference is worse.

## 4. Page (web and desktop)

### W1 The player above the pages
**Goal:** the voice goes on in the library, through another model and with a dialog open. No new design; a plain "Playing" pill may stand in for W2.
**Files:** new `player/`: `HeardBook.tsx` (holds today's playback hooks, mounted once above the pages), `playerStore.ts` (who is heard and shown, `useSyncExternalStore`), `heardBook.ts` (pure rule of §1.3). Changed: `App.tsx`, `desktop/DesktopApp.tsx`, `ReaderPage.tsx`, `ReaderScreen.tsx`, `usePlayback.ts`, `useMediaSession.ts`, `useDocument.ts`, `useVoices.ts`, `useSpeechEngine.ts`,
`useListeningState.ts`, `useBookRemoval.ts`, `api/audio.ts`. `shared-cases/heard-book.json`.
**Steps:** 1 tests for today's playback as it is; 2 move the hooks whole; 3 engine out of the reader's key, voices and health asked again when the engine changes; 4 sentence requests that can be cancelled; 5 heard book remembered for a reload.
**Traps:**
- Ubuntu 22.04: everything in `clipPlayer.ts:30-42` stays true. The element is emptied only when nothing is heard any more, not when a page goes.
- Step 4: with `x-request-id` the browser asks permission first (a preflight) for each address, so for each sentence. Measure; over 5 ms, send the id in the address instead.
- While the shell changes the model, requests wait (`engine_host.rs:262-275`), they don't fail. The page must not treat this as "the engine failed".
- `usePlayback` moves the place, saves it and draws; only what is drawn stays with the reader, so a sentence doesn't draw the library again.
**Dependents checked:** jump history and step back (go along), notes that pause (`useNotePause`: speaks to the heard book, from either book), `onListeningChange` (stay awake), `stopReadAhead` (only when the heard book ends), backup (`openBook`), page recovery, exports, first-run screen, import queue, window title (stays the shown book's), web version without a shell.
**Tests:** case file; 1,000 random moves between screens with a fake sound: no pause that nobody asked for; model change in the middle of a sentence; 30 quick jumps leave at most 3 jobs queued (this is the proof for the fault in §4.2, written first); reload; remove; the listening tests on all six Linux systems and the freeze test for old WebKit.
**Done when:** those pass on Ubuntu 22.04, and time from Play to sound is not longer than in 0.3.1.

### W2 Small player, another book, messages, errors
**Goal:** §1.4–§1.7, §1.9, no. 9, 14, 15. **Files:** new `components/SmallPlayer/`, `ListenButton/`, `utils/shortTitle.ts`, `utils/audioErrors.ts`; `MiniPlayer`, `ModalDialog` (a place for the player), `SettingsDialog`, `DesktopCornerCard`, `ImportCard`, `useImportQueue` (nothing opens while a book plays), `useOpenedFiles`, `useReaderShortcuts`, `toastPlacement`, `BookMenu` (Make an audiobook…).
`shared-cases/short-title.json`, `audio-errors.json`.
**Must not change:** the pill inside the heard book; Esc and focus in dialogs; one message at a time in the corner; the smoke test, which opens a PDF by argument and expects the book to open when nothing plays.
**Dependents checked:** `Space` is blocked under any modal (`useReaderShortcuts.ts:35`): only the settings dialog lets it through; `reservedRoom`; the export message's "Open book"; both answers to question 2 are one line.
**Tests:** every row of §1.2 that is the page's; no overlap at 720 × 540, 200 % letters, all papers; focus order; names for screen readers; a title of 200 characters, an RTL title, an empty one.
**Done when:** a two-hour script of moves in the real window has no silence but the pauses.

### W3 Find that only looks, double-click
**Goal:** §1.8, no. 3, 4, 5, 17. **Files:** `ChaptersPanel/{SearchField,FoundList,ChaptersRail,ChaptersSheet}`, `useBookSearch`, `useChaptersPanel`, `ReadingView.tsx`, `utils/moves.ts`, `ReaderScreen.tsx`.
**Must not change:** chapters, bookmarks and the slider still move the voice; Esc; notes in the results; the bookmark sign is pressed without waiting.
**Tests:** stepping with 0, 1, 250 places and while more load; a new search in the middle; double-click, triple-click, drag, press on page number and code; press in a book that is only shown. **Done when:** a double-click never moves the place.

### W4 Library
**Goal:** no. 2, 6, 7, 8, 10, 11. **Files:** `LibraryPage`, `LibraryHeader`, `RecentDocumentList`, `DropZone` (split: card for an empty library, line while adding, drop layer for all screens), `useLibrary`, `config/shortcuts.ts`, keys list.
**Must not change:** damaged and waiting books, notes that wait, rename, remove with Undo, focus after a cancelled import, the first-run screen's own file button.
**Tests:** new, started, finished, heard, outdated and damaged book; 300 books; Ctrl O with the dialog cancelled; Windows' own find field stays closed (by hand). **Done when:** one press in the library starts any book.

### W5 Page look
**Goal:** §2.1–2.5, 2.8. **Files:** new `components/PageLook/`, `utils/pageLook.ts`, `assets/fonts/` with licences; `styles/tokens.css`, `appearance.ts`, `settings.ts`, `utils/{theme,backupSettings}.ts`, `public/theme.js`, `ReadingView.module.css`, `BlockView.tsx` (one attribute), `ReaderStrip`, `ReadingTab`. `shared-cases/page-look.json`.
**First:** measure a change of letters in a book of 1,000 pages on Ubuntu 22.04. Load a font before it is applied, or the text is laid out twice.
**Must not change:** the page with usual values: pictures of before and after are the same, pixel for pixel, at 5 widths, 7 sizes and 2 themes; `lectrice.theme` keeps an old value; room for bookmark signs; page numbers beside the text; `useWindowTheme` (the window's frame follows Light or Dark).
**Dependents checked:** `keepPlaceWhile`, follow-scroll, note card, found words (CSS highlights in every paper), figures (keep their paper), contrast tests, backup both ways with the phone, old backups, theme before the first paint.
**Tests:** contrast of every pair; all mixes at 200 %; nothing wider than the window; quiet changes two blocks only. **Done when:** a change is on the screen in under 1 s in the large book and the line stays in place.

### W6 ⋯ panel and pauses setting
**Goal:** no. 12, 13, 16, 18, §3.2. **Files:** `PlayerPopover/*`, `SleepPicker`, `VoicePicker`, `useSleepTimer.ts`, `utils/{sleepTimer,time}.ts`, `useVoiceSample.ts`, `settings.ts`, `ReadingTab`, `useSentenceAudio.ts` (clips ahead are asked for again after a change; the one that is heard stays).
**Must not change:** the four usual sleep times and the phone's rules in `sleep-timer.json` (new cases are added, none changed). The fade must end at the volume that is set, also on the sample's element.
**Tests:** timer at 1 and 180 minutes, + and − around fives, fade ends with the last word and not in the pause; volume with fade, sample and restart; a sample that fails, one after the other, leaving in the middle; "done at" over midnight; time left with each pause setting.
**Done when:** a sample always hands the voice back to the book.

## 5. Desktop

### D1 The voice in its own process
**Goal:** §5. **Files:** new `crates/lectrice-desktop-voice/` (program, protocol, limits), new `crates/lectrice-desktop-infra/src/voice/` (launcher, client, tries); `composition/mod.rs` (`load_bundle_engine`), `worker_build.rs` (both programs), `engine_host.rs` (quit), `tauri.worker.conf.json`, `scripts/{build-release,build-windows,linux-needs,smoke-test,check-linux-packages}`, licences.
**Steps:** 1 protocol with hostile-input tests; 2 the program; 3 client with tries and watchdog, tested with a program that breaks on order; 4 wiring and packages; 5 after C2: the app without the speech library inside.
**Must not change:** engine id, revision, voices, order at the gate (`CpuGateTurns`), the check of free memory before a load, one model in memory during a switch, going back to the old model.
**Dependents checked:** the app's own engine and the phones' second one use the same function; `Weak` engine handles in `EngineHost` decide when the old model is gone, so the process must have ended when the last handle does; the mark for loads that ended the app (`voice_models.rs`) stays for one version; real-time factor and logs; quitting during a sentence, an export and a load.
**Tests:** die before Ready, in a sentence, between two; hang; wrong number, rate, version, length; half a clip; kill from outside during listening, export and work for a phone; program missing or of another build; damaged model file; low memory; app killed → program gone; nothing of the text in any log; no handle or child left after 100 model switches.
**Measure** against 0.3.1: Play to sound, per sentence, memory, installer size.
**Done when:** ending the program 50 times during a chapter leaves no hole but short waits, and the targets of §5.4 hold. **Way back:** a constant picks the engine inside the app.

### D2 Desktop shell
**Goal:** the core's pin, `backup_restore` with several open books, font licences in About, the one window when nothing works, no. 14 with a real keyboard, the note at closing.
**The note first as a question:** a test that types until the window closes, 200 times, also under load, with the page, the bridge and the saved file logged by length only. It must name which of the three candidates of §4.2 it is. If none shows, nothing is changed and the finding is written down.
**Files:** `src-tauri/src/{backups.rs,window_close.rs,commands/*}`, `licenses.rs`, page: `StartupState`, `leftNotes.ts`, `useWindowClosing.ts`. **Must not change:** a page that doesn't answer never keeps the window open; closing twice closes.
**Done when:** 200 of 200 notes are whole, and an update over 0.3.1 keeps everything of R11.12.

### D3 Windows on GitHub
**Goal:** §6. **Files:** `.github/workflows/windows-release.yml`, `scripts/{build-windows.ps1,smoke-test.ps1,compare-installers.*}`, `native/fetch.sh` or its twin, `docs/windows-release.md`.
**Steps:** 1 today's app built there and compared with the cross-built 0.3.1; 2 install, start, PDF; 3 the three levels of listening; 4 update over 0.3.1; 5 the voice program after D1.
**Must not change:** the cross-build stays as the way back for this version; pinned inputs; C runtime linked in; Lectrice never becomes the default PDF app.
**To check there:** which virtual loudspeaker may be used on such a machine (its licence, its checksum); whether the web view is there already; Tauri's own NSIS and its checksum; whether the page can be watched through the web view's debugging port in a release build, without shipping it open.
**Done when:** a green run gives an installer whose list of files matches, and a broken voice program, a missing DLL and a silent voice each turn it red.

## 6. Phone

### A1 Column width
**Goal:** §2.7. **Files:** `ReaderText.kt`. **Must not change:** upright phones, pixel for pixel. **Dependents checked:** code boxes that scroll sideways, figures, bookmark marks at the left, the held menu, reading band, follow-scroll, the loading and error views.
**Tests:** a Compose test at 412, 868 and 1280 dp for the text's width, and a drag that starts at the free side; seen on a device before and after. **Done when:** 640 dp is the widest line. Small enough to go out earlier in a 0.2.x.

### A2 Five faults
**Goal:** §4.2: sample (stop, always hand back), model in memory, "previous", decoder, import after a swipe. Each with its failing test first.
**Files:** `CoreVoiceSamplePlayer.kt`, `Voices.kt`, `EngineHost.kt`, `PlaybackService.kt`, `Media3PlaybackController.kt`, `AudiobookSlicer.kt`, `ImportQueue.kt`, `BackgroundWorkService.kt`, `WorkCenter.kt`.
**Must not change:** "previous" at the first sentence starts it again; the headset's double press; an export that holds the engine; the rule that everything ends at a swipe while paused; the import's notification says "Adding a PDF" without a name and starts while the app is in front.
**Dependents checked:** samples are played by reader, settings, export page and first run; `modelChanged` is called after downloads, imports and "Use this"; the work service's kinds and Android's time limits for them.
**Done when:** the five tests pass and a long import survives a swipe on a device.

### A3 Two books and the small player
**Goal:** §1 on the phone. **Files:** `Media3PlaybackController.kt`, `ReaderViewModel.kt`, `ReaderUiState.kt`, `ReaderScreen.kt`, `Pill.kt`, `MainActivity.kt` (player above the screens, one place for messages), `LibraryViewModel.kt`, `LibraryScreen.kt`, `BookFinder.kt`, `Removal.kt`; new `HeardBook.kt`, `ShortTitle.kt`, `SmallPlayer.kt`.
**Steps:** 1 the reader keeps an order of its own and stops loading the player when it opens; 2 taking over and the way back; 3 small player on the screens; 4 messages; 5 find that only looks; 6 library row and card.
**Must not change:** lock screen, headset, car and resume after the system ended the app (`resumeLastBook`: the last heard book); the Listen view over the lock screen, which shows only the heard book; audiobook source per book; "Prepare this chapter"; the notes' rules.
**Dependents checked:** every use of `isInPlayer` and `playback.state` in the reader: header, banner, back button, bookmarks, prepare, helper lines, export page, slow-phone tip; `RemovalController`; backup's open book; `ReadAheadController.onBook` and the helper follow the heard book only.
**Tests:** the shared cases; process ended with another book shown; rotation; call and headset with another book shown; TalkBack; 200 % letters at 360 dp; the round button and the pill don't meet.
**Done when:** every phone row of §1.2 passes on a 2019 phone, screen on and off.

### A4 Page look, pinch, screen on
**Goal:** §2 on the phone. **Files:** `LectriceTheme.kt`, `Type.kt`, `res/font`, `Settings.kt`, `PreferencesSettingsStore.kt`, `ReaderText.kt`, `FigureBlock.kt`, new `PageLookSheet.kt`, `PinchSize.kt`, `KeepScreenOn.kt`, licences.
**Must not change:** usual values, pixel for pixel; an old stored size or theme; without the switch the screen is never kept on (test).
**Dependents checked:** cover colours, sheets and notifications in the new papers; system bar icons; two new sizes together with Android's own 200 %; Listen view (own letters, only the paper changes); zoom in pictures and pages, which has its own pinch.
**Tests:** contrast; pinch against tap, hold and scroll with real touches; the line between the fingers stays; each way that ends "screen on"; a book of 1,000 pages. **Done when:** pinching runs without dropped frames on a 2019 phone **(target)**.

### A5 New core, pauses, time left, backup
**Goal:** pin 0.6.0; `SpeakArgs.pauses`, `SpokenAudio.pause_ms`; setting with "Hear it"; export with the setting; time left, "New" and "Finished"; backup fields.
**Files:** `rust/lectrice-ffi/*`, `SentenceDataSource.kt`, `SleepWatch.kt`, `PlaybackOrder.kt`, `Progress.kt`, `ExportViewModel.kt`, `SettingsScreen.kt`, `CoreBackup*`.
**Must not change:** no pause is added while playing from a file; a changed setting makes only the coming items new (as a voice change does, `keepPlayingAt`); the phone transfer.
**Tests:** shared cases; fade ends with the word; new phone with an old computer and the other way round; expected against real size of an export within 3 %. **Done when:** a recording shows §3.2 at 1× and 2×.

### A6 Build on GitHub, sign here
**Goal:** §6. **Files:** `.github/workflows/android-release.yml`, `app/build.gradle.kts` (a build without a key only when asked for by name), `scripts/{sign-release,compare-apks}.sh`, `docs/android-release.md`.
**Must not change:** a release build without a key still fails by default; the checks of `check-release-apk.sh` and `check-transfer-rules.sh`; checked Gradle files.
**Tests:** the signed file installs over the published one and keeps its library; one changed byte in the downloaded file is noticed; the workflow has no secrets and only read rights. **Done when:** the comparison shows only the signature.

## 7. Before the release

**T1 Security.** Voice program: messages, limits, environment, handles, what a harmful text or voice file can reach. Backup: new fields, two open books. `documents/find`: size, log. `x-pause-ms` and `gap`: ranges. Dropped files on every screen: same checks as before. Workflows: actions by commit, rights, no secrets, artifacts by checksum. Fonts and virtual sound device: where they come from.
**T2 Black box.** Rules of §10 by someone who doesn't see the code: Linux (Ubuntu 22.04 and a new one), the Windows installer, a phone of 2019. Besides the rules: a two-hour script with recorded sound; 1,000 random moves; screen reader; update from the published versions; old and new version paired; an older version that opens a new backup; log search for invented words and titles.
What needs a person: ear test of the three pause steps in the finished apps (their lengths were chosen by ear on 2026-12-26, §3.2), a real call, lock screen and headset, media keys on a real keyboard.
**T3 Last review** of code, screens and every fix.
**R Release,** each step only with the maintainer's word: core tag → apps' pins → Linux and Windows workflows → test **those** files → Android signed → notes → pre-releases.
The notes say plainly: what was not tested on a real Windows PC; that no reader with weak eyes or dyslexia tried the page; that books get longer with natural pauses (technical books by 10 to 14 %), and how to get the old sound; that a place found no longer moves the voice; that a press on text waits a quarter of a second on the computer.
