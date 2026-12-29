# 12 · Errors, states and slow phones

Status: **spike** (the slow-phone bands and which phones get Prepare come from M1; the error handling is decided).

## 1. Goal

Every failure has one name (the shared registry), one place where it shows, plain words that say what to do, and a way
out. Every screen has a defined empty / loading / error / offline / slow-phone look. A phone that makes speech slower than
the user listens gets an honest, one-time explanation and a fix, never a broken experience.

## 2. User flow

1. Something fails → the user sees a banner, a sheet, a snackbar or a status line (never a stack trace or an error code).
2. The message says what happened and offers the next step ("Try again", "Download", "Continue", "Set 1.25×").
3. Recoverable problems fix themselves where possible (retry, skip one sentence, fall back to the default voice), and say
   so only when the user would notice.

## 3. Rules & logic

### 3.1 The error table (registry `lectrice-domain/src/error.rs` + core C26)

| Name | Code | Op. | Where it can happen | Shown as | Copy | Recovery |
|---|---|---|---|---|---|---|
| `UploadTooLarge` | 1002 | yes | import | L4 sheet | "“atlas.pdf” is 312 MB. Lectrice opens PDFs up to 200 MB." | OK |
| `PdfInvalid` | 1003 | yes | import | L4 | "“file.pdf” looks damaged or isn't a PDF." | OK |
| `PdfEncrypted` | 1004 | yes | import | L4 | "“report.pdf” is password-protected. Save an unprotected copy in another app and try again." | OK |
| `PdfNoText` | 1005 | yes | import | L4 | "“scan-2019.pdf” is a scanned image with no text inside, so there's nothing to read aloud. Lectrice can't read scans yet." | OK |
| `FileUnreadable` (new) | 4006 | yes | import, model zip import | L4 / import sheet | **new** "“file.pdf” couldn't be opened. If it's in a cloud folder, download it first and try again." | OK |
| `DocumentNotFound` | 1101 | yes | open a book, resume (incl. media resumption of a removed book, file 21) | snackbar on the Library | "That book isn’t in the library any more." | back to Library |
| `DocumentDamaged` | 1106 | yes | open a book whose saved data can't be understood | as `DocumentNotFound` | "This book’s saved data is damaged. Add its PDF again to repair it." | add the PDF: place, bookmarks and name stay where they can still be read |
| `SentenceNotFound` | 1102 | yes | playback | — | — | the book is read again and goes on at the place that the core has now; if the sentence still isn't there, as `SpeechSynthesisFailed`; log `warn` |
| `VoiceUnknown` | 2001 | yes | playback, export start | — (playback) / sheet (export) | export: "That voice isn’t available." | playback: goes on in the default voice; log |
| `SpeechEngineUnavailable` | 2002 | yes | play, sample, export | banner in the heard book's reader and its Listen view, pill and small player "The voice stopped" | see "When the voice has stopped" | "Try again" loads the voice anew and reads on; an export waits for the voice and goes on by itself (file 10 §3.7) |
| `SpeechSynthesisFailed` | 2003 | no | one sentence | message on any screen (file 25 §3.6); an export says it when it is done | "One sentence couldn’t be read. It was left out."; export: "3 sentences could not be read." | once more, then left out; the third in a row stops the voice (file 09 §3.5), or pauses the export |
| `CorrectionNotFound` (new) | 2004 | yes | a switch on the page "Words" | below the entry | "This couldn’t be changed. Try again." (as for every other error there; a full phone has its own words, file 11 §3.4) | the switch goes back |
| `ExportNotFound` | 3001 | yes | export page | — | — | page resets to E1; log |
| `ExportNotReady` | 3002 | yes | save/share before done | — | — | buttons are disabled until done; log if it happens |
| `ExporterUnavailable` | 3004 | yes | export start (no AAC encoder: practically never) | sheet | **new** "Audio export isn't available on this phone." | OK |
| `ModelMissing` | 4001 | yes | play, Listen view, export | L5 banner, pill "Voice not installed" | "Voice not installed. You can read now and listen after the download." | "Download" → S2 |
| `ModelDownloadFailed` | 4002 | yes | download | S3c-style banner | **new** "The download failed. Try again." | "Try again" |
| `ModelChecksumMismatch` | 4003 | yes | download, zip import | S3c / import sheet | "Part of the download was damaged. Retrying…" then "Try again"; zip: **new** "This file isn't a Lectrice voice model." | retry once automatically |
| `StorageFull` | 4004 | yes | import, download, export (predicted before start; or mid-export, any stage), save to Audiobooks, cache, position save | L4 / S3d / E6 (before start) / E5, E5b (paused, parts kept) / snackbar (save) / silent (cache) | per place (files 01, 03, 10, 20) | "Free up space" → Settings → Storage (file 20); then Continue (exports, file 10 §3.12) / Try again; a partial export (E7) |
| `ExportPaused` | 4005 | yes | (registered, not raised) | — | — | — |
| `StorageFailed` | 9001 | no | any write | snackbar | "Something went wrong saving data." | log with the cause |
| `Internal` | 9999 | no | anywhere | snackbar | "Something went wrong." | log with the cause |
| `UploadMissingFile` 1001, `PdfTooComplex` 1010, `PdfReadFailed` 1011, `PdfReaderMissing` 1012, `NotEnoughMemory` 1013 | | yes | import | L4 | file 03 §3.6 | OK |
| `RequestInvalid` 1000, `RouteNotFound` 1006, `MethodNotAllowed` 1007, `RequestCancelled` 1008, `ExportFormatUnsupported` 3003 | | | HTTP-only or programming errors | as `Internal` | | log at `error` (a bug) |

Rules:

- `core:data` maps `CoreException.Failed(name, …)` → `LectriceError(ErrorName)`; anything unknown → `Internal`.
- The **primary** name decides the message (`StorageFull` is primary over `StorageFailed`, core C22).
- User-facing text comes from `strings.xml` per name (+ per place); the core's `user_message` is never shown (it's English
  developer text).
- File names in messages are the display names (shown, never logged).
- Snackbars of a screen: one at a time, 4 s (8 s with an action), 12 dp above the pill / collapsed button / FAB; a new one
  replaces the old one; TalkBack announces them (polite). What isn't about the screen itself is a message of the app: file 25
  §3.6, also for the order of the two.
- **A place that couldn't be saved** (`StorageFull`, `StorageFailed`) is such a message, on any screen, once; it comes again only
  after saving had worked in between.

**When the voice has stopped** (which failure does that: file 09 §3.5), the heard book's reader has a banner under the status bar, and so
has the open Listen view, between its top bar and the text (file 06 §3.9):

| Why | Text | Button |
|---|---|---|
| No voice can be loaded | "The voice couldn’t start. Try again, or download it again in Settings." | "Try again" |
| The same, for lack of memory | "There isn’t enough free memory for the voice. Close other apps, then try again, or pick a smaller voice model in Settings." | "Try again" |
| Three sentences in a row | "The voice stopped: three sentences in a row couldn’t be read." | "Try again" |
| No sound output | "Lectrice can’t play sound: this phone’s sound output doesn’t work. Check the speaker or headphones, then try again." | "Try again" |
| The audiobook file is gone (file 23 §3.7) | "This book’s audiobook file can’t be read. It may have been deleted or moved. Go on with this phone’s voice, or find the file again: ⋯, then Audio." | "Use this phone’s voice" |

- "Try again" reads on at the same sentence, as Play does.
- The banner can be closed, for the reader and the Listen view together. It is there again after a press on the pill's status, when the
  voice stops once more, and when somebody comes to the book from the small player or the Library.
- On every other screen the small player says "The voice stopped"; a press on it leads to the banner. A book that is only shown has
  no banner.
- **A voice model that was just chosen and can't be loaded** doesn't stop the voice: Lectrice goes on with the one before and says so
  (file 16 §3.5).

### 3.2 Screen states (summary; each feature file has the detail)

| Screen | Empty | Loading | Error | Offline |
|---|---|---|---|---|
| First run | — | S3 progress, S4 sample spinner | S3c, S3d, EngineFailed | S3b; zip import works |
| Library | L2 | 3 placeholder rows after 150 ms | inline banner + Try again | no change |
| Import | — | L3 / L3b | L4, a message or a notification (file 03 §3.7) | no change |
| Reader | — | spinner after 150 ms; "Updating this book's text…" | snackbar in the Library, or "Try again", which opens the book again without starting the voice (file 04 §4) | no change |
| Pill, small player | no small player before the first Play | Preparing | "The voice stopped" / "File missing" / "Voice not installed" | no change |
| Chapters | R8c | — | — | no change |
| Export | E1 | estimate placeholders ≤ 300 ms; opened from the Library also a spinner, "Updating this book's text…" | E6 / E5 / E5b / failed / sheets; opened from the Library without its book: back there, with a snackbar (file 10 §3.13) | no change (only the inline model download needs a network) |
| Settings | — | storage "…" | "—" | no change |
| Words | — | "…" | "The list couldn’t be read." + Try again; a refused switch goes back and says so | no change |
| Storage screen (file 20) | "No books yet." | "…" per number | "—" per number | no change |

The app needs a network **only** for the model download (and the GitHub link). Everything else works offline.

### 3.3 Slow phones

**Bands (spike plan §6, sustained RTF on that phone):** green ≤ 0.6 · amber 0.6–0.9 · red > 0.9.

- **Catching up:** the player buffers mid-play (not within 2 s after play, a jump or a seek) → status "Catching up…" with a
  spinner (pill, Listen view). It clears when audio resumes.
- **The tip (R7):** shown when a Catching-up happens **and** `rtf_median × speed > 0.95` (the cause is the speed, not a one-off
  stall). At most **once per book** (DataStore set `slowTipShown`), dismissible (✕), never while audio keeps up. A warn card
  12 dp above the pill.
  - `best` = the highest speed with `rtf_median × speed ≤ 0.9`.
  - "This phone makes speech a little slower than you listen at {speed}, so Lectrice pauses now and then to catch up. {smooth}
    plays smoothly." where `{smooth}` = "{best}", or "1× or {best}" when `best` is above 1× (e.g. "1× or 1.25×") · button "Set
    {best}". When no speed fits, the second sentence and the button are left out.
  - A second button "Prepare this chapter while charging" (R7p, file 14).
  - Only in the reader of the heard book, and not while the computer makes the audio (file 24).
- `rtf_median` comes from `speech_stats()` (core C17), asked every 30 s while the voice model is held for reading, and belongs to that model.
  There is none, and so no tip, until about ten sentences were made with it, also after a change of the model (file 16 §3.5).
- Dismissing or using the tip marks it shown for that book.

### 3.4 Low memory

- `onTrimMemory(TRIM_MEMORY_BACKGROUND)` or higher **while not playing and no export running** → `stop_read_ahead`,
  `unload_engine()` (Kokoro was reported at ~830 MB on iOS; Android is measured by the spike).
- While playing, nothing is unloaded for that (the foreground service keeps the process important).
- **Before a voice model is loaded** the app looks whether there is the memory for it: 490 MB, for Full quality 640. With less it isn't
  loaded, and §3.1 says what the user sees. **With a computer that helps** the look comes later: not at Play, but when the phone's own
  voice is to be loaded (file 24 §3.6).
- The document UI model of a reader that isn't visible may be dropped and rebuilt (it's re-mapped from `get_document`).

### 3.5 Native crashes in the engine

A C++ abort inside sherpa-onnx kills the process (uniffi can't catch it; spec §5.3). PDFs are read in a process of their own, so
one that breaks its reader doesn't end the app. **Not built yet:** to avoid a crash loop,

- Before `reload_engine`, DataStore `engineLoading = true`; after it returns, `false`.
- At app start, if `engineLoading` is still true → `engineCrashCount += 1`, `engineLoading = false`. After a successful load
  and 1 minute of use → `engineCrashCount = 0`.
- If `engineCrashCount ≥ 2`, the engine is **not** loaded automatically; the pill shows "The voice stopped" and the banner offers
  "Try again" (one manual attempt).

### 3.6 Process death and restore

| Where the user was | What comes back |
|---|---|
| Library | rebuilt from `list_recent`; if a book had been played, the small player with it, paused |
| Reader of the heard book (`Reader(docId)` on the saved back stack) | the document reloads; the position from `meta.json`; paused |
| Reader of a book that was only shown | the heard book is back, paused, in the small player; this one is only shown again. If the heard book can't come back, this one is the heard one, paused |
| Listen view / a sheet / the export page in the player sheet | restored from `rememberSaveable` view state, paused |
| The export page that was opened from the Library | the page, for the same book, with the small player if a book had been played; the Library, if its book is gone (file 10 §3.13) |
| A note that was being written | its sheet with what was typed |
| Settings, Words, Model page, Storage | restored, with the small player |
| First run, downloading | S3 rebuilt from the worker's state |
| Playing in the background | playback stops with the process; media resumption continues it (file 09 §3.9) |

Larger letters or another language in Android aren't a restart: only the window is built anew, and everything stays, also the voice
(file 25 §3.7).

## 4. States

This file *is* the states reference; see §3.2.

## 5. Edge cases

- **Two errors at once** (e.g. engine failed while a download runs): the Library banner order is engine failed > download
  running > not installed; the pill shows the most specific state.
- **StorageFull while saving a position:** the message of §3.1; retried at the next save (file 13 §3.2).
- **Repeated `SpeechSynthesisFailed` on one specific sentence** (bad input): left out every time; the sentence is still shown;
  logged with its id only.
- **An error of the book before, told just after another one took over:** nothing happens to the new book.
- **The tip at 1× on a red phone:** the "no speed fits" text, plus Prepare if it exists.
- **Thermal throttling:** the RTF rises, the tip may show (it's measured, not guessed). The read-ahead governor (file 08
  §3.3) reduces read-ahead at SEVERE and stops it (and pauses exports) at CRITICAL; nothing is shown for that except the E3
  heat line on a paused export and its notification. The spike records heat (spec §15.4).
- **Android cleared our audio cache** (system "Clear cache" or low storage, file 20): not an error; clips are made again;
  at most "Preparing audio…" / "Catching up…".

## 6. Where it lives

| Piece | Module |
|---|---|
| `ErrorName` enum + `LectriceError` | `core:model` |
| Mapping `CoreException` → `LectriceError`; crash-loop flags (not built) | `core:data` |
| What a failed sentence means: `PlaybackErrorPolicy` | `core:playback` |
| Strings | each feature's `res/values/strings.xml`, keyed by name; the messages of the app in `core:designsystem` |
| `StatusBanner`, `Snackbar host`, `SlowPhoneTip` | `core:designsystem` / `feature:reader` |
| Catching-up detection | `core:playback` (player state + timing) → `PlaybackState.status` |
| Core | registry (existing + C26), `speech_stats` (C17), C22 `StorageFull` mapping |

## 7. Data and persistence

DataStore: `slowTipShown` (set of document ids). Not built: `engineLoading`, `engineCrashCount`.

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| One registry for both apps, codes 4xxx for device-neutral names | spec C4 (done in core v0.2) | 2026-10-23 |
| `FileUnreadable` 4006 added | Opus (C26) | 2026-10-24 |
| Tip trigger `RTF × speed > 0.95`, "best" speed `≤ 0.9`, once per book | Opus | 2026-10-24 |
| Skip a failing sentence after one retry; stop after 3 in a row | Opus | 2026-10-24 |
| Its own words for three failures in a row and for no sound output; "Try again" reads on | Opus | 2026-12-26 |
| Crash-loop guard (2 crashes → no auto-load) | Opus | 2026-10-24 |

Open (spike): the bands per phone and whether red phones get Prepare-first (file 14).

## 9. Done when

- [ ] `ErrorRegistryTest` passes (names and codes equal in Rust and Kotlin).
- [ ] Every row of §3.1 that can be triggered by a test hook shows the listed copy and recovery.
- [ ] On a throttled test (fake RTF 1.2 via a debug hook) at 1.5×, the tip says "1× or …" correctly and "Set" applies it; it
      never shows again for that book.
- [ ] Killing the process in each place of §3.6 restores as listed.
- [ ] Each reason of "When the voice has stopped" shows its text, on another screen the small player says it, and "Try again"
      reads on.
- [ ] A simulated engine abort twice in a row leaves the app usable with "The voice stopped" (once §3.5 is built).

## 10. Design screens

L4, L5, R7, R7p, R9, S3c, S3d, E3, E5. New, need a design pass: E5b, E6 (file 10), the Storage screen's states (file
20).
