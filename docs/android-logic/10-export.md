# 10 · Export the whole book (M4B)

Status: **decided** (needs core C10, C12, C18, C19, C24, C30; C23 proposed). How well common players read our chapter
marks is an M4 test. The "not enough space" and partial-export screens (E6, E7) are new and need a design pass (§10).
Compared with the app: the export page as a screen of its own, from the Library (§3.13), on 2026-12-27; what the page says (§3.1),
pauses (§3.2), length and size (§3.4), the model (§3.6), paused exports (§3.7), the notifications (§3.10) and a full phone (§3.12) on
2026-12-29. The rest of this file is the plan and wasn't.

## 1. Goal

Turn a whole book into **one M4B audiobook file with chapter marks**, in the background, surviving Android's limits on
long jobs, so the user can listen in any audiobook app. The user picks the **voice**, the **model quality** (Fast,
Full quality or Small), the **speed** (baked into the file, same pitch) and whether code, tables and footnotes are read. **M4B only** (no
MP3: license, user 2026-10-23).

## 2. User flow

1. Two ways lead to the same export page (E1), each by **Export audiobook** ("Pick the voice, quality and speed"):
   - the player sheet, for the heard book: the page slides in, the sheet goes full height;
   - the Library, for **any** book: hold it → its sheet → a screen of its own. Another book can be read meanwhile (§3.13).
2. E1 shows four groups and a pinned footer with a live estimate:
   - **Voice** (the one that is set for all books; tap to expand the list with samples),
   - **Quality** ("Fast" / "Full quality" / "Small"; a model that isn't installed shows "Download · 140 MB"),
   - **Speed** (0.75×–2×, default 1×, with a note),
   - a line about the pauses: "The pauses are those of your settings: Natural." (§3.2),
   - **Read code & tables aloud** and **Read footnotes aloud** switches,
   - the reassurance card, and the footer: "about 8 h 10 min · about 242 MB" / "Takes about 2 h on this phone" /
     **Start export (about 2 h)**.
   - **If the phone hasn't room for it** (§3.11): the footer turns into the E6 "not enough space" state: needed vs free, and
     two ways on: **Free up space** (→ Settings → Storage, file 20) or **Export part of the book** (→ E7, chapters that fit,
     the fitting range already picked).
3. Start → E2: "Exporting · 42 %", "Part 21 of 49 · about 1 h 10 min left", "Listening comes first: the export slows down
   while you listen.", **Pause**, **Cancel export**. A notification (N3) shows progress with Pause / Cancel. The user can
   leave the page, the book or the app.
4. **An export that stands still says why, and can always be cancelled** (§3.7). If Android stops the job (daily limit), E3: "Paused by
   Android…" + **Continue now**; it also continues by itself when the app is opened. One that waits for its voice, for a cooler phone or
   for the charger goes on by itself when that is there.
5. Out of space mid-export (another app filled the phone) → the export **pauses and keeps its finished parts** → E5
   ("…21 of 49 parts are kept, so nothing is lost…") + **Continue** / **Free up space** / **Cancel export** (§3.12).
6. Done → E4 "Audiobook ready" · "8 h 10 min · 242 MB · M4B" · how many sentences could not be read, if there were any · **Listen from
   this file** (file 23 §2) · **Save to Audiobooks** ("Audiobook players will find it there"; moves the file, file 20 §3.4) · **Save
   as…** · **Share** · "Make another version" · "This audiobook keeps the pauses it was made with."

## 3. Rules & logic

### 3.1 Which state the page shows

The page shows **this document's latest export** (`list_exports(docId)`, newest first):

| Record | Page | Main copy (first brief §10.1 / v2 brief §4, else **new**) |
|---|---|---|
| none, or the latest is `cancelled` | **E1** | — |
| `queued`, another export (other book) is being made, whatever its model | E2 "waiting" | "Waiting for another export to finish." and "42 %" (no bar movement) · "Pause" · "Cancel export" |
| `queued` with `waiting_for_engine` while no other one is being made, or `running` with `waiting_for_other_speech` | E2 "waiting" | "This export waits while you listen and continues when you stop." and "42 %" · "Pause" · "Cancel export" |
| `running` | **E2** | "Exporting · 42 %" / "Part 21 of 49 · about 1 h 10 min left" / "Listening comes first: the export slows down while you listen." · "Pause" · "Cancel export" |
| `paused` by its user | E2 "paused" | "Paused · 42 %" · primary "Continue" · "Cancel export" |
| `paused`, the voice could not read three sentences in a row | a banner | "The voice could not read three sentences in a row. The finished parts are kept." · "Paused · 42 %" · "Continue" · "Cancel export" |
| `paused`, its voice is gone or can't be loaded | a banner | "The voice for this export stopped or can’t be loaded. Look in Settings if its voice model is still installed, or close other apps. It continues by itself when the voice is there." · **"Waiting for the voice · 42 %"** · "Continue now" · "Cancel export" |
| `paused` by Android's time limit, or because the app was ended | **E3** | "Paused by Android. Long background jobs have a daily time limit. It continues when you open Lectrice." · "Paused · 42 %" · "Continue now" · "Cancel export" · "Samsung phones may stop it sooner: allow unrestricted battery" |
| `paused` for heat or battery | E3 variant | "Paused while the phone is hot. It continues when it cools down." · "Paused · 42 %" · "Cancel export" / "Paused to save battery. It continues while charging." · "Paused · 42 %" · "Continue now" · "Cancel export" |
| `paused` by `StorageFull`, stage `Parts` | **E5** | "The export stopped: the phone ran out of space. 21 of 49 parts are kept, so nothing is lost. Free up space and continue." + line `body-s` "Needs about {needed} free · {free} free now" · "Paused · 42 %" · "Continue" (disabled while free < needed) · text "Free up space" · "Cancel export" |
| `paused` by `StorageFull`, stage `Assemble` | **E5b** | "All 49 parts are made, but there isn’t room to put them together. Free up about {needed − free} and continue." + the same needed/free line and buttons |
| `failed` | E5 style (err banner) | "The export stopped and can’t continue. Start it again." · primary "Start again" (→ E1) |
| `done` | **E4** | "Audiobook ready" · "8 h 10 min · 242 MB · M4B" · "3 sentences could not be read.", if some were left out (§3.7) |

- Why an export is paused is found out in one place (`whyPaused`), and what one waits for in another (`whyWaiting`), for the page, the
  notification and the Storage screen, so all three say the same of it. When each kind goes on: §3.7.
- Under the page header of E2–E5 a summary line: "Heart · Full quality · 1×" (voice name · quality · speed).
- **One unfinished export per document** (a UI rule): while one is unfinished, E1 isn't reachable for that book (cancel
  first). Exports of different books are made one after the other; in which order: §3.6.

### 3.2 E1 choices

| Group | Options | Default | Rules |
|---|---|---|---|
| Voice | the 28 voices (file 16) | the voice that is set for all books (file 16) | row: `record_voice_over` · "Heart" / "American English · female" · ⌄; expands to 6 rows + "All 28 voices", each with a sample button |
| Quality | **Fast**, **Full quality**, **Small**, each with its model and build (file 01 §3.1) | the model in use | subtitle: "In use · 169 MB", "Installed · 384 MB" or "Not downloaded" (radio disabled + text button "Download · 140 MB", which runs the file 01 download inline: "Downloading · 38 %" + 4 dp bar; when done the row becomes selectable, not auto-selected) |
| Quality note | shown when the picked model isn't the one in use | — | "This export uses the small model. While you listen, it waits and continues when you stop.", or "…the fast model…", "…the full quality model…" (20 dp `info` icon, `body-s` `fg2`) |
| Speed | 0.75× to 2× in steps of 0.05, six known ones one tap away (file 16 §3.3) | **1×** (not the listening speed) | note at 1×: "Normal speed. Your audiobook app can still change it."; other: "Baked into the file: it plays at 1.5× everywhere, at the same pitch." |
| Pauses | no choice here | those of the settings (file 16 §3.6) | the line "The pauses are those of your settings: Natural."; another choice in Settings changes the estimate at once. The line isn't there when what is chosen is a file that was begun already: that one goes on with its own pauses |
| Read code & tables aloud · Read footnotes aloud | two switches | the global settings | affect only this export |

**An export keeps what it was started with until it is done:** the pauses, what is read aloud and the switched words (file 16 §3.7). So a
file never changes in the middle, whatever is set meanwhile. One that version 0.2 began ends with the short pauses and the words of that
version.

There is **no Format control** (M4B only). The mockup's Format group, its "Spec change" badge and MP3 notes are dropped.

### 3.3 Start checks (in order)

1. A bundle is installed and the picked one is installed (else the Start button is disabled with the row's "Download").
2. **Space** (§3.11): computed live with the estimate, so the footer already shows E6 before the user taps. On tap it is
   checked once more (free space may have changed); if it no longer fits, the page switches to E6 instead of starting.
3. Notification permission asked if never asked (file 17); never blocking.
4. `start_export` with the document, voice, engine id, speed, what is read aloud, pauses and range (core C10, C12, C30, C53; no range for
   the whole book). The core refuses an unknown voice (`VoiceUnknown`) or a missing document.
5. The work service starts (§3.7). Page → E2 (or E2 "waiting").

### 3.4 The estimate (footer)

- Inputs: `estimate_export` with the same choices as the start (core C18) → `audio_ms_1x`, `cached_ms_1x`. The pauses are in the first
  one, and in the second one, too, as they cost no work.
- **Length** = `audio_ms_1x ÷ speed` → "about 8 h 10 min" (minutes rounded; ≥ 1 h as "h + min"). How near it is depends on the book, as a
  voice reads names and numbers more slowly: with Natural, four technical books got up to 7 % longer than it said. The pauses are exact.
- **Size** = `output seconds × 8 240 bytes` (64 kbit/s, and 3 % for the container) → "about 242 MB" (≥ 1000 MB: "about 1.2 GB"). The
  length of a finished file on E4 is counted from its size by the same number.
- **Time to make** = `(audio_ms_1x − cached_ms_1x) × RTF(bundle)`, where RTF(bundle) is, first available: the sustained
  `speech_stats().rtf_median` if that bundle is loaded and has ≥ 10 samples; the last value stored for that bundle on this
  phone (`rtf.<model id>`, saved whenever stats are read); the usual number for such a phone and that model, which the app has.
  What was measured with one bundle is never used for another, also not right after "Use this" (file 16 §3.5).
  Rounded: < 5 min → "a few minutes"; < 1 h → nearest 5 min ("about 40 min"); ≥ 1 h → nearest 10 min, " 0 min" dropped
  ("about 2 h", "about 2 h 10 min").
- Footer copy: line 1 "about {length} · about {size}", line 2 "Takes {time} on this phone", button "Start export ({time})".
- Recomputed on every choice change (debounced 150 ms, off the main thread); the two lines cross-fade 120 ms (0 under
  reduced motion); one `polite` live region.
- Example values: 1× ≈ 8 h 10 min / 242 MB; 1.5× ≈ 5 h 27 min / 162 MB; 2× ≈ 4 h 5 min / 121 MB (the mockup's are smaller: it had no
  container in them).

### 3.5 Export state machine (core record + UI)

```mermaid
stateDiagram-v2
  [*] --> Queued: Start
  Queued --> Running: the core picks it (engine matches)
  Queued --> Queued: waiting (another export / another model loaded)
  Running --> Paused_User: Pause, or three sentences in a row that can't be read
  Running --> Paused_System: time limit, app ended, heat, battery, model can't be loaded
  Running --> Paused_EngineSwitch: the voice is gone
  Running --> Paused_StorageFull: StorageFull while writing a part or assembling (parts kept)
  Paused_System --> Queued: Continue now (not on a hot phone), or by itself (§3.7)
  Paused_EngineSwitch --> Queued: Continue now, or by itself (§3.7)
  Paused_User --> Queued: Continue
  Paused_StorageFull --> Queued: Continue
  Running --> Done: all parts + assemble
  Running --> Failed: any other error (final; parts deleted)
  Queued --> Cancelled: Cancel export
  Paused_User --> Cancelled
  Paused_System --> Cancelled
  Paused_EngineSwitch --> Cancelled
  Paused_StorageFull --> Cancelled
  Running --> Cancelled
  Done --> [*]
```

- **Cancel** asks first: **new** dialog "Cancel this export?" / "The parts made so far are deleted." / "Keep exporting" ·
  "Cancel export". Cancel deletes the parts (core).
- **Parts:** the core writes ~10 listening-minutes (at 1×) per part and records each finished part, so at most one part's
  work is lost on any stop (core C5, done in v0.2).

### 3.6 One engine, several models (core C12)

The core holds one engine. The app's work service decides which model is loaded for exports:

- **Listening is active** = playback is Playing / Preparing / Catching up, or was so less than 60 s ago.
- While listening is active → the model that is **in use** (Settings) stays loaded. An export that needs another one waits: "This export
  waits while you listen and continues when you stop."
- When listening is not active and an export needs another model → that one is loaded; the export runs.
- **In turn, one at a time:** what is being made keeps its model until it ends, as it would lose the part that was begun. Then come the
  exports of the loaded model, then the oldest one. After the engine was built anew, the one that was being made goes on first.
- When the user presses play meanwhile → the model in use is loaded, then the book plays (the user sees "Preparing audio…" a few seconds
  longer). The core pauses the export when the engine is built anew, and the service lets it go on at once: it waits again. At most its
  open part is made again.
- Never two engines in memory.
- **A model that isn't installed, or doesn't load:** the export is paused at once and waits for the voice (§3.7), it alone, and the next one
  has its turn. If only memory is short, it is paused after 30 tries, one a second.
- When the model of an export doesn't load and it isn't the one in use, the listener's own voice hasn't failed: no banner says so, and
  books are read as before.

### 3.7 Running in the background (spec §8.2–8.3)

- Exports are made while the app's one foreground service for work runs, `BackgroundWorkService` (file 17 §3.4): type `mediaProcessing`
  on API 35+, `dataSync` below; notification N3. It looks after them every second, picks the model (§3.6), pauses them for heat and
  battery, and ends when nothing is left to do. **No export goes on without it:** the service starts first, then the export goes on. Where
  Android refuses to start it (the app is closed), the export stays paused until the app is opened.
- **While an engine is being loaded or let go, the service doesn't judge the exports.** For these seconds the core has nothing that speaks
  and says of every export that the system has paused it. So an export goes on after Play, a voice sample or another voice model, however
  long the loading takes.
- **Android's time limit** (Android 15+, 6 hours in 24): all exports are paused, the notification says so, the service ends. When the app
  comes to the front the limit begins anew. **Not built:** going on in short runs while charging, with the app closed.
- Priority: export jobs are priority 3 on the speech worker; listening always comes first (E2's note). `seconds_left` is
  the work left on this export alone, without the waiting. While other speech has gone first for 10 s, the export is
  still `running`, with `waiting_for_other_speech`; Prepare and exports with the same model take turns (with another one: file 14 §3).
- Samsung battery optimisation may stop it sooner (UNVERIFIED per device): E3's text button opens the system page
  (file 17).
- **Heat and battery** (the governor's rules 5 and 7, file 08 §3.3): thermal status CRITICAL or higher pauses every export; so do battery
  saver, and a battery at 15 % or less that isn't being charged. Heat comes first when there is both. The page and the notification say the
  reason that holds now: when the phone gets hot or cools down meanwhile, the words change without a sound.
- **"Continue now" or "Continue" while the phone saves battery is its user's choice, and that wins** over battery saver and over the 15 %.
  One press is enough, whatever the export was paused for: what counts is the phone's state at the press, not the reason on the page.
  This export is made to its end. A battery saver that comes on again doesn't pause it, and the choice outlives the app's process. It ends with
  the export or with its user's own Pause. Another export follows the usual rule. **Heat wins over it:** the export is paused, and goes on by
  itself once the phone is cool, though it still saves battery.
- **A sentence that the voice can't read is left out,** as in listening, and the export goes on. The page and the notification of the
  finished audiobook say how many: "1 sentence could not be read." / "3 sentences could not be read." The third one in a row pauses the
  export instead.

**Paused exports.** The finished parts are always kept. When one goes on, and what is said:

| Paused by | It goes on | What the page says |
|---|---|---|
| **Pause** is pressed | only with Continue | "Paused · 42 %" |
| **three sentences in a row** that the voice can't read | only with Continue | "The voice could not read three sentences in a row. The finished parts are kept." |
| **the phone is full** | only with Continue | E5 or E5b (§3.12) |
| **the voice is gone,** or its model can't be loaded | when the app comes to the front, when a voice was loaded, installed or chosen, after "Try again". After 3 tries without a new part only when the app comes to the front. **While its model isn't installed** none of these is a try: it goes on when that one is there again | "Waiting for the voice · 42 %", and the reason |
| **heat, battery** | with "Continue now" (battery only), else when the reason is over: then at once when the app comes to the front, else after 2 minutes, in which the phone must be at MODERATE or cooler. Opening the app cools no phone and charges none: before that it changes nothing | "…It continues when it cools down." / "…It continues while charging." |
| **Android's time limit, or the app was ended** | when the app comes to the front | "…It continues when you open Lectrice." |
| **the engine was built anew** while it was made (a listener needs another model, a computer was paired) | at once | nothing |

- **"Cancel export"** is there in every one of these cases, **"Continue" or "Continue now"** in all but one: on a hot phone the export would
  be paused again at once, so the page only says what it waits for.
- **Pause and cancel need no voice model,** so they work also when it was deleted or memory is short. Continue does need one; without one
  the export stays paused, and the page says: "No voice can be loaded. Look in Settings if a voice model is installed, or close other apps."
- After every pause the notification comes, too (§3.10), except when the app was ended: then nobody is there to send it. It comes once: an
  export that still waits for a cooler phone or the charger isn't told again when the app is opened.
- An export that its user paused never goes on by itself, whatever happens later.
- The cause "heat" or "battery" is known only while the app runs. After a restart such an export counts as paused by Android and goes on
  when the app is opened.
- **The battery runs empty, or the app is ended in the middle of a part:** after the next start the export goes on from its finished parts,
  and only the part that was cut off is made again. Each finished part is written to the disk before the core notes it down.

### 3.8 Encoding (Kotlin side of the exporter port; spec §8.4)

- `AacEncoderSink` implements the ffi `AudioEncoderSink`: `MediaCodec` **AAC-LC, mono, 24 kHz, 64 kbit/s**, one `.m4a` per
  part via `MediaMuxer`, written to `…/parts/<exportId>/part-NNNN.m4a.partial` and renamed on `finish_part` (which returns
  the sample count).
- `assemble`: remux every part into one `.m4b` (`MediaExtractor` → `MediaMuxer`, no re-encoding, timestamps offset by the
  previous parts' durations), then a small post-step writes the chapter marks as a **Nero `chpl` box** (plus a QuickTime
  chapter text track if the M4 player test shows it's needed), the title (book title) and artist (from the core target),
  and (proposed) the cover tile as `covr`.
- Chapter marks come from the core (`ChapterMark { title, start_ms }`, already divided by the speed, C10); proposed C23 takes
  them from the TOC (levels ≤ 2).
- The finished file: `filesDir/lectrice/exports/<docId>/<file name per C10, C30>.m4b` (app storage; counted under
  Lectrice in Android's Settings, file 20 §3.1). Parts are deleted by the core after done, failed or cancel, **never after a
  `StorageFull` pause** (C24).

### 3.9 Saving and sharing (E4)

- **Save to Audiobooks** = a **move** (file 20 §3.4): first `getAllocatableBytes ≥ file size + 50 MB` (else the
  `StorageFull` snackbar with "Free up space"), then MediaStore insert with `RELATIVE_PATH = Audiobooks/Lectrice/` (API 29+),
  `IS_PENDING = 1` while copying, then 0; MIME `audio/mp4`; display name `{Title} - {Voice}.m4b`, or
  `{Title} - {Voice} - 1.5x.m4b` when the speed isn't 1×, plus ` - Ch. 7–12` for a partial export (§3.11), with
  `/\:*?"<>|` and control characters removed, cut at 120 chars. A duplicate name is renamed by MediaStore. Then the private
  file is deleted and `mark_export_saved(id, uri)` (C19) stores the new place. Success → snackbar **new** "Saved to
  Audiobooks/Lectrice." and the E4 button becomes **new** "Saved to Audiobooks" (disabled). A failed copy deletes the pending
  item; the private file stays.
- **Save as…:** SAF `CreateDocument("audio/mp4")` with the same suggested name; streamed copy; the file in Lectrice stays.
- **Share:** `ACTION_SEND`, type `audio/mp4`, a `FileProvider` URI (in Lectrice) or the MediaStore URI (in Audiobooks), with
  `FLAG_GRANT_READ_URI_PERMISSION`.
- Settings → Storage lists, opens, shares and deletes exports in both places (C19, file 20 §3.5).
- **Make another version** → E1 with the previous choices pre-filled (the done export stays listed).

### 3.10 Notifications

| When | Text | Actions |
|---|---|---|
| Running | "Exporting The Long Book · 42 %" / "Heart · 1× · M4B" + progress bar | Pause, Cancel |
| Waiting | "Export waiting · The Long Book" / "Continues when you stop listening." | Cancel |
| Paused by its user | "Export paused · The Long Book" | — |
| Three sentences in a row couldn't be read | the same title / "The voice could not read three sentences in a row. The finished parts are kept. Continue it in Lectrice." | — |
| The voice is gone or can't be loaded | the same title / "The voice stopped or can’t be loaded. It continues by itself when a voice works again." | — |
| Out of space | the same title / "The phone ran out of space. Free up space, then continue it in Lectrice." | — |
| Paused for heat / battery | the same title / "The phone is hot. It continues when it cools down." or "Saving battery. It continues while charging." | — |
| Paused by Android's time limit | the same title / "It continues when you open Lectrice." | — |
| Done | "Audiobook ready · The Long Book", and "3 sentences could not be read." if some were left out | — |
| Failed | "The export stopped · The Long Book" | — |

- A tap opens the app as it was left. **Not built:** straight to the export page, and buttons on the notification of a paused export.
- "Exporting" and "Export waiting" are one notification for all the work, and about the export that is being made.
- Each export has a notification of its own for how it ended or why it stands still. One that is ready, or has failed, is told at once, also
  while others are still made; a paused one when the work ends. Those that come together make one sound.
- **When it goes on, its own notification goes away:** nothing says "paused" of an export that is made again.
- Running and waiting use the channel "Downloads and exports" (importance low), the others "Export results" (default importance). Android
  16 Live Updates (a progress chip) are a later option (v2 brief §2), not v1.

### 3.11 Space: predict, check, and export part of the book (user 2026-10-24)

**Prediction** (pure Kotlin, `ExportSpaceCheck`, JVM-tested; inputs from `estimate_export`, C18 + C30):

| Symbol | Formula | Notes |
|---|---|---|
| `output_s` | `audio_ms_1x ÷ 1000 ÷ speed` (of the whole book or the picked range) | the book's 1× estimate, with the pauses (README §4.7) |
| **F** (final file) | `output_s × 8 000 B/s × 1.03` = `output_s × 8 240` | AAC-LC mono 64 kbit/s = 8 000 B/s; **+3 %** for the table of the sound frames, the chapter box and part joins (`CONTAINER_OVERHEAD = 0.03`). Checked with a real audiobook of 35 min 47 s: 17.6 MB, within 1 % |
| **P** (temp parts) | ≈ F | on Android the parts are already AAC `.m4a` (not WAV); the only uncompressed audio is the sentence being encoded, in memory. The open `.partial` part (≤ ~5 MB) is inside P. Export clips are not written to the audio cache |
| **M** (safety margin) | `max(100 MB, 10 % × F)` | covers a book that is read more slowly than estimated (§3.4) and leaves the phone usable |
| **needed** (new export) | `P + F + M = 2F + M` | the peak is during assemble: every part plus the final file, before the parts are deleted |
| needed (resume, stage Parts) | `(F − bytes of finished parts) + F + M` | Kotlin sums the part files' sizes |
| needed (resume, stage Assemble) | `F + M` | |
| **free** | `StorageManager.getAllocatableBytes(getUuidForPath(filesDir))` | includes cached files Android is willing to delete (ours and other apps') |

- The size that is shown is F, too ("about 242 MB"); only the margin is for the check alone.
- Example: 8 h 10 min at 1× → F ≈ 242 MB, M = 100 MB, needed ≈ 584 MB.
- **Fits** when `needed ≤ free`. **Not built:** when it fits only by clearing caches (`File.usableSpace < needed ≤ free`), Start first
  calls `StorageManager.allocateBytes(uuid, needed)`, which makes Android delete cached files now; an `IOException` there → E6.
- Recomputed with the estimate (debounced 150 ms) and again on Start.
- "Save to Audiobooks" needs another F later, while it copies; that is checked when the user taps it (§3.9), not here.

**E6 · Not enough space** (the E1 page, footer state; Quiet v2 style: a `warnBg` / `warnFg` card, radius 12, `info`-style
20 dp `sd_card_alert` icon, in place of the footer's line 2 and button):

- `body` 500 **new** "Not enough space for the whole book."
- `body-s` **new** "It needs about {needed} free. The phone has {free}."
- Primary **new** "Export part of the book" → E7 with the suggested range (hidden when no chapter fits, below).
- Secondary / text **new** "Free up space" → Settings → Storage (file 20), opened with `requestedBytes = needed − free`, which
  shows a banner at its top: **new** "Free up about {x} to export this book." + text button "Open phone storage"
  (`StorageManager.ACTION_MANAGE_STORAGE` with `EXTRA_REQUESTED_BYTES`). Coming back recomputes E1.
- Nothing fits (not even the suggested start chapter): only "Free up space", with **new** "There isn't room for even one
  chapter. Free up about {x} and try again."
- Line 1 of the footer (length · size of the whole book) stays, so the user sees what they asked for.

**E7 · Export part of the book** (a pushed page inside the sheet, like E1; back returns to E1 keeping the choices):

- Header "Export part of the book"; under it `body-s` `fg2` **new** "{free} free on this phone. The whole book needs about
  {needed}."
- Two rows (56 dp): **From** "7. Long Documents" ⌄ and **To** "12. Indexes" ⌄. Each opens the chapter list (a sheet) with
  one row per chapter: the chapter title (file 07 `isChapterNode` entries, top level; front matter before the first chapter
  is one row **new** "Beginning" when it has playable sentences) and its meta "about 42 min · about 21 MB". Picking a From
  after the To (or a To before the From) moves the other end to the same chapter. The range is **contiguous** (one file
  with continuous chapters).
- A book **without chapters** (R8c): the rows pick pages instead, in steps of the export plan's parts (each ~10
  listening-minutes, labelled by its first printed page: "p. 1", "p. 23", …).
- **Suggested range** (pre-filled): start = the chapter of this book's own place (the voice's, if it is the heard book, else the
  saved one, file 13; never another book's), or the first chapter when the book isn't started or is finished; end = the furthest chapter from there such that `2 × Σ F(chapters) + M ≤ free`. If
  the start chapter alone doesn't fit, there is no suggestion (E6 shows "Free up space" only).
- Footer (the E1 footer): line 1 **new** "Ch. 7–12 · about 3 h 5 min · about 91 MB"; line 2 "Takes about 45 min on this
  phone"; button "Start export (about 45 min)". If the picked range doesn't fit: line 2 becomes **new** "Doesn't fit: needs
  about {needed}, {free} free" in `warnFg`, the button is disabled, and a text button **new** "Pick what fits" restores the
  suggestion.
- Start → `start_export(…, range = { from_sentence, to_sentence })` (C30); then E2 as usual. The summary line under the
  header gains "· Ch. 7–12" (or "· p. 23–118"); E4 reads "Ch. 7–12 · 3 h 5 min · 91 MB · M4B".
- The file: chapter marks only for the chapters inside the range, timed from the range start (C30); title metadata
  "{Title} (Ch. 7–12)"; MediaStore name gets " - Ch. 7–12".
- A partial export is its own target (C30's same-target rule includes the range). "One unfinished export per book" still
  holds. "Make another version" opens E1 for the whole book (range cleared).

### 3.12 Out of space during an export (C24; fixes the earlier contradiction)

The earlier text said E5 "keeps the parts" while the core's rule was "an error fails the job and deletes its parts", and
C24 only covered errors while writing a part. **Now, everywhere:** a `StorageFull` at **any** step (writing or finishing a
part, saving the record, assembling the final file, writing its chapter box) **pauses** the export with reason
`StorageFull` and **keeps every finished part**. Only the open `.partial` part is dropped (at most ~10 listening-minutes
of work redone); during assemble the half-written `.m4b` is deleted and the record's `stage` is `Assemble`. `Failed` (parts
deleted) is only for other errors.

Then:

1. The page shows E5 (stage Parts) or E5b (stage Assemble) with "Needs about {needed} free · {free} free now" (§3.11 resume
   formulas); the notification says "The phone ran out of space. Free up space, then continue it in Lectrice." (§3.10).
2. **It goes on only with Continue** (§3.7). **Not built:** going on by itself once there is room again (a `StorageWaitWorker`, a look
   when the app comes to the front or after something was deleted in Storage).
3. **Continue** is enabled when `free ≥ needed`; tapping it when space ran out again in the meantime just pauses again with
   `StorageFull` (no parts lost).
4. Listening keeps working meanwhile: its cache is in `cacheDir`, which Android clears under pressure (file 20).

### 3.13 The export page of any book, from the Library

**The way in.** Library → hold a book → **"Export audiobook"**, the first row of its sheet, with the words of the player sheet's row.
Without a voice model, also while the first one is being downloaded, it says "Needs the voice" and can't be pressed. A model that is installed
but couldn't be loaded doesn't disable it.

**What it is.** The same page with the same states, choices and rules as in the player sheet, as a screen of its own:

- The book needn't be open, and isn't opened by this: it stays where it is in the Library, and what is heard doesn't change. A book
  that is read reads on, with the small player at the bottom (file 25 §3.5).
- Under the header stands the title of the page's book, in one line: the small player can name another one.
- The footer stands above the small player. Where less than 96 dp would be left for the choices (large letters on a small phone, a
  phone on its side), it isn't pinned but stands at the end of the choices and scrolls with them.
- No added PDF opens by itself over the page; a message tells of it (file 03 §3.4).

**Until the book is read** there is a spinner, with Back and the title. If its text has to be made anew first (file 03 §3.4), "Updating
this book’s text…" stands under the spinner. Back ends that; the book stays as it was. If it is the heard book, the player gets the new
text before the page does.

**"Listen from this file"** (E4) also listens: the file becomes the sound of its book (file 23 §2), the page gives way to the book's
reader, and the book plays, also if it was the heard one and paused. Another book that is read meanwhile gives way as with "Listen
to …" and waits for "Go back" (file 25 §3.3). Back then leads to the Library. If the file can't follow the text, or can't be read, the
page stays and says so. **"Use this phone’s voice"** (when the file is gone) only closes the page; no voice starts. Neither of them moves a
user who has left the page meanwhile.

**The way out:**

| What happens | Where the user is then |
|---|---|
| Back | where he came from, the Library |
| the words of the small player, or "Open" in a message | in that book's reader; Back leads to the export page again |
| "Free up space" | Settings → Storage; Back leads to the export page, its choices are kept |
| the book is removed in Storage | the export page goes with it (file 21 §3.2) |
| the book isn't there any more, or can't be read | the Library, which says "That book isn’t in the library any more." or "This book’s saved data is damaged. Add its PDF again to repair it." |
| Android ended the process | the page is there again for the same book, with the usual choices; if its book is gone, as in the row above |

An export that runs goes on in every one of these cases, except when its book is removed.

## 4. States

| State | Shown |
|---|---|
| Loading the page | the estimate shows "about …" placeholders for ≤ 300 ms, then numbers; as a screen of its own first a spinner, until the book is read (§3.13) |
| Empty | n/a (always E1 or a record) |
| Error | E5 / E5b / failed (above); a refused start shows a sheet with the registry text |
| Not enough space before start | E6 (§3.11); E7 to export part of the book |
| Offline | no difference (only the inline model download needs the network) |
| Slow phone | the time estimate is higher; E2's "time left" uses the core's measured rate |
| No voice model at all | "Export audiobook" is disabled in the player sheet and in the Library's book sheet: **new** "Needs the voice" |

## 5. Edge cases

- **8-hour book on Android 15+:** crosses the 6-hour foreground limit → E3 → continues when the app is opened, from the next part.
- **Phone restarted mid-export:** the core loads the job as paused (System); it goes on when the app is opened.
- **Book re-cleaned (cleaner version bump) while an export is paused:** when it goes on, the finished parts stay if the book still says
  the same in them; else the export begins again. A file never holds two texts.
- **Its voice model was deleted:** the export is paused and waits for the voice (§3.6, §3.7). It goes on once that model is installed again.
- **The voice stops each time after a moment:** each try costs a load of the model and the part that was begun, so after 3 tries without a
  new part it waits until the app is opened. One that gets a part further each time goes on as often as it takes.
- **Listening to the same book during its export:** both work; clips made for listening are reused by the export if they
  match (same voice + engine), and vice versa (export clips are not cached; listening clips are).
- **Two exports of different books:** one after the other (§3.6), also with two models; the second shows "Waiting for another export to
  finish." One that can't be made (its model is gone, or its user paused it) holds up no other.
- **Cancel during assemble:** the core cancels after the current step; the target file is removed.
- **MediaStore save fails** (full disk): the pending item is deleted; snackbar with the `StorageFull` text + "Free up
  space"; the file in Lectrice is untouched.
- **Space frees up while E6 is showing** (the user deleted something in another app): E1 recomputes on resume and on every
  choice change; the footer goes back to "Start export".
- **The suggested range is the rest of the book** (it all fits from the current chapter): E7 still opens, pre-filled; the
  user may pick earlier chapters, which may not fit.
- **The book is removed during a pause** (file 21): the export is cancelled at purge.
- **Android clears our audio cache to make room:** good; that space counts in `free`, so the check never blames our own
  cache.
- **A very short book** (one part): one part, assemble, done.

## 6. Where it lives

| Piece | Module |
|---|---|
| `ExportPage` (E1–E7), `ExportViewModel` (choices, range, estimate, space check, record → page state) | `feature:reader` |
| The page as a screen of its own (§3.13): `ExportScreen`, `ExportBook` (reads its book) · its place among the screens: `Screen.Export`, `Navigator.listenFrom`, `closeWithoutBook` | `feature:reader` · `app` |
| `ExportSpace` (§3.11 formulas, suggestion, the times in words) · why an export is paused: `whyPaused` · what it waits for: `whyWaiting` | `core:model` (pure) |
| `ExportRepository` (`exports`, `estimate`, `start`, `pause`, `resume`, `cancel`, `delete`, `saveToAudiobooks`, `freeBytes`, `systemPauseCause`) | `core:model`; `CoreExportRepository` in `core:data` |
| The work in the background: `BackgroundWorkService`, `WorkCenter` · whose turn it is: `inTurn` · which paused export goes on when: `PausedExports` · the words of the notification: `exportResult` · `AacEncoderSink`, `Mp4Tags` (`chpl`, title) | `core:work` |
| Heat and battery (§3.7) | `app` (`ExportConditions`) · for which export they count: `WorkCenter.pauseCauseOf` · the kept choice: `BatteryChoices` in `core:data` |
| Core | `start_export`, `list_all_exports`, `pause_export`, `pause_all_exports`, `resume_export`, `cancel_export`; the export runner, parts and plan; C10 speed (time-stretch), C12 bundle per export, C18 estimate, C19 delete/list-all/file size/location, C24 pause reasons + out-of-space pause at every stage, C30 range (partial export) + per-chapter estimates, C23 TOC chapter marks (proposed), C53 pauses, C57 what a failing voice does to an export |

## 7. Data and persistence

- Core: `exports/<exportId>.json` (records, now with speed, engine, range, pauses, the switched words, pause reason, stage, error, how many
  sentences were left out, file size, location), parts under `exports/parts/<exportId>/`, the final file under `exports/<docId>/` until
  it's moved to Audiobooks (all in `filesDir/lectrice/`, file 20).
- Preferences: the ids of the exports that their user continued on a low battery (`BatteryChoices`); `rtf.<model id>` (last measured sustained RTF on this phone).
- Exports are in no backup and don't go to a new phone.

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| **M4B only**; the mockup's Format choice is dropped | user | 2026-10-23 |
| Choices: voice, model quality, speed (baked in), read code | approved v2 design + user | 2026-10-23 |
| Speed default 1× on the export page (not the listening speed) | approved mockup (E1 defaults) | 2026-10-23 |
| An export for another model than the one in use waits while you listen | v2 brief §1.4 (approved) | 2026-10-23 |
| Time-stretch after synthesis (Sonic) in the core | v2 brief §1.4 + Opus (C10) | 2026-10-24 |
| One unfinished export per book; ~~FIFO across books~~ → what is being made ends first, then those of the loaded model, then the oldest | Opus | 2026-10-24 / 2026-12-29 |
| Cancel asks first | Opus (new copy) | 2026-10-24 |
| Out of space pauses (parts kept) **at every stage**, incl. assemble; auto-continues when there's room (the second part isn't built) | design E5 + user + Opus (C24) | 2026-10-24 |
| Predict the size (`2F + max(100 MB, 10 % F)`, F with +3 % overhead) and check `getAllocatableBytes` before starting; if it doesn't fit, offer Free up space or a partial export with the fitting range suggested | user (2026-10-24) + Opus (formula) | 2026-10-24 |
| Partial export = one contiguous chapter (or page) range, suggested from the saved place forward | Opus | 2026-10-24 |
| Save to Audiobooks moves the file (no double space) | Opus (recommendation, file 20 §3.4; README open question 1) | 2026-10-24 |
| Heat (CRITICAL) and battery saver / low battery pause a running export | Opus (file 08 governor) | 2026-10-24 |
| "Make another version", waiting/paused/failed texts, done notification | Opus (new copy) | 2026-10-24 |
| Cover tile embedded as `covr` | Opus, proposed | 2026-10-24 |
| An audiobook of any book from the Library's book sheet, with the same words as in the player sheet | Opus | 2026-12-25 / 27 |
| An audiobook gets the pauses of the settings, no choice of its own; a file that was begun keeps its pauses and words | Opus (core contract 0.6 §1.4, §6) | 2026-12-25 / 28 |
| A sentence that can't be read is left out and counted; three in a row pause the export | Opus (core contract 0.6 §1.4) | 2026-12-25 |
| An export whose voice stopped goes on by itself, with a limit of 3 tries without a new part; one paused for heat or battery when that is over | Opus | 2026-12-28 |
| "Continue now" wins over battery saver for that export, up to its end or its user's pause; none while the phone is hot, and heat wins | user | 2026-12-29 |
| The same at 15 % or less without the charger: a button that does nothing must not be there | coordinator | 2026-12-29 |

Open (M4 test): whether Smart AudioBook Player, VLC and Apple Books read our `chpl` marks, or a QuickTime chapter track is
needed too.

## 9. Done when

- [ ] E1 shows the four groups (no Format); the footer matches §3.4 for every speed and all three models (JVM tests on the
      formatting; device check with a generated book).
- [ ] A generated 8-hour book exports across the 6-hour limit on the S26 Ultra (or a test hook that simulates the timeout),
      resuming from the next part (spec M4 line).
- [ ] At 1.5× the file's duration = 1× duration ÷ 1.5 ± 2 %, and it sounds like in-app listening at 1.5× (user ear check).
- [ ] Chapter marks appear in at least two of the three players named in §8; their times match the TOC within 1 s.
- [ ] Pause / Continue / Cancel (with the dialog) work from the page and the notification.
- [ ] A full disk mid-export → E5; freeing space → Continue → done, with no part redone except the open one.
- [ ] A full disk during assemble → E5b with every part kept; freeing space → Continue → it finishes.
- [ ] Each row of the table "Paused exports" (§3.7): the page and the notification say why; what goes on by itself does so at the moment
      that is named there, with the app closed, too, or, where Android refuses that, when it is opened.
- [ ] The voice of an export stops (a paired computer that goes away, a model that can't be loaded): "Waiting for the voice"; it goes on
      when a voice is there again, and is tried at most 3 times without a new part.
- [ ] An export that its user paused stays paused through all of that.
- [ ] Play, and then a voice sample, while an export is made, on a phone that has to load the engine anew for it: the export goes on.
- [ ] Battery saver on and an export paused by it, the app opened several times: no new notification, and no part is begun.
- [ ] "Continue now" with battery saver on: made to the end, also with battery saver switched off and on, and after the app was ended; a second
      export stays paused. The same with a battery below 15 %.
- [ ] The phone gets hot after "Continue now": paused, without that button; cooled down for 2 minutes it goes on by itself.
- [ ] Sentences that can't be read are missing in the file; the page and the notification say how many.
- [ ] The same chapter exported with Short, Natural and Long: the length and the size fit the estimate, and the later chapters begin with
      their titles.
- [ ] With a test file filling the phone so only half the book fits: E1 shows E6 with needed/free; E7 suggests a range
      whose `2F + M` fits; the export of that range has only those chapters, timed from 0.
- [ ] `ExportSpaceCheck` JVM tests: the formulas of §3.11 for new / resume-parts / resume-assemble, the suggestion (start
      at the saved chapter; none when the start chapter doesn't fit; no-TOC page steps).
- [ ] Measured F vs predicted on three generated books: within the 10 % margin.
- [ ] An export with another model waits while playing and continues ≤ 70 s after pausing; never two engines (memory log).
- [ ] Two books are exported with two models: the first one is finished without a break, then the second one; each is told as soon as it is
      ready. With the model of one of them deleted meanwhile the other is finished, and the first goes on once its model is back.
- [ ] Save to Audiobooks moves the file to `Audiobooks/Lectrice/` (the copy in Lectrice is gone, Lectrice's storage drops);
      an audiobook app finds it; Share works from both places.
- [ ] From the Library, an export of one book is started while another one is read: no gap, and the page names its own book.
- [ ] "Listen from this file" there: that book's reader opens and plays from the file; "Go back" brings the other book back.
- [ ] As a screen of its own at 360 × 640 dp, 200 % font and with the small player, and on a phone on its side: every choice and every
      button can be reached.
- [ ] No book title in logs (the notification shows it on the device only).

## 10. Design screens

E1, E1v, E1q, E2, E3, E4, E5, R4x, N3 (E1x and the Format group are superseded: MP3 dropped).

**New, needs a design pass (Opus brief → Fable, in the approved export style of `design/2026-10-23-android-quiet-v2.html` and
`docs/2026-10-23-android-quiet-v2-brief.md` §5.4: same header, body, pinned footer):** E6 (not enough space: footer warn
card; also the "nothing fits" variant), E7 (export part of the book: From/To rows, chapter list sheet with sizes, footer
fits / doesn't fit; no-TOC page variant), E5b (out of space while assembling), E5 with the needed/free line and "Free up
space", E3 heat / battery variants, E4 "Saved to Audiobooks" state, and the Storage screen banner "Free up about … to
export this book" (file 20).
