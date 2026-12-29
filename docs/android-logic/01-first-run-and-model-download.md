# 01 · First run and model download

Status: **decided**. The models, their sizes, the space they need, the download of one archive and the import (§3.1, §3.2, §3.4, §3.5,
§3.8) were compared with the app on 2026-12-29.

## 1. Goal

On the first start, explain Lectrice in one screen, let the user **pick one of three voice models** (Fast, recommended, 140 MB; Full
quality, 350 MB; Small, 140 MB; nothing pre-selected), download it safely (resumable, checked against a hash compiled into the app)
or import it from a file, and end with a playable voice sample. Reading works without the model ("Not now, just read").

## 2. User flow

1. App starts. If **no bundle is installed** and onboarding was never finished → **S1 Welcome**. Otherwise → Library.
2. S1: "Get the voice" → S2. "Not now, just read" → Library with the L5 banner; onboarding counts as finished.
3. **S2 Choose model:** three cards, none selected, "Recommended" on Fast, and "Not sure? Pick Fast."; the primary button reads "Choose a
   model" (disabled). Tapping a card selects it (S2s) and the button becomes "Download 140 MB" or "Download 350 MB". "Import from a
   file…" is always there.
4. Tap Download:
   1. If notification permission was never asked (API 33+) → the permission sheet (file 17, "download" variant), then the
      system dialog. The answer never blocks the download.
   2. Space check (§3.2). Not enough → S3 in state **S3d**, nothing starts.
   3. If the network is metered → **S2b** dialog: "Wait for Wi-Fi" (download waits for an unmetered network) or "Download
      now".
   4. The download starts → **S3**.
5. S3 shows progress, speed and time left. The user may **Pause** (S3a, "Resume"), **Cancel** (back to S2, the card stays
   selected), or "Meanwhile, open a PDF" (→ Library; the download continues, see §3.6).
6. When the archive is in, checked and unpacked → **S4 Ready**: the sample card ("Heart · American English"); tap
   play to hear the sample line. "Open a PDF" and "Go to library" → Library, where the round button opens a PDF (file 03).
   A book that is read meanwhile reads on during the download, with the small player (file 25 §3.5), and a second model that is
   installed changes nothing for it (file 16 §3.5).
7. **Import from a file…** (S2): the system picker for the `.tar.bz2` of a model; Lectrice checks it (§3.5); on success → S4; on
   failure → an error sheet, back to S2.
8. Later, from Settings → Voice model (file 11) or the export page's "Download · 140 MB" (file 10), the same download runs
   for another model.

## 3. Rules & logic

### 3.1 The models (the manifest)

The list is compiled into the app (`ModelSpec` in `core:data`), one entry per model:

| Name | Id | Engine id | Line under the name | Description | Download | On the phone |
|---|---|---|---|---|---|---|
| **Fast** (recommended) | `kokoro-lectrice-fast` | `kokoro-v1.0-lectrice-fast-v1` | "Kokoro 82M v1.0 · Lectrice build, runs partly in 8-bit" | "Fastest. Sounds the same as Full quality in our tests." | 140 MB | 169 MB |
| **Full quality** | `kokoro-en-v1_0-fp32` | `kokoro-v1.0` | "Kokoro 82M v1.0 · original, 32-bit" | "The largest download." | 350 MB | 384 MB |
| **Small** | `kokoro-lectrice-small` | `kokoro-v1.0-lectrice-small-v1` | "Kokoro 82M v1.0 · Lectrice build, stored in 8-bit and 16-bit" | "Sounds like Full quality, at Full quality's speed." | 140 MB | 169 MB |

- Each entry also has the address, the SHA-256 and the exact size of its archive, the core's variant (C11; Fast and Small are both
  `int8` there, and their engine ids tell them apart) and the name of its model file.
- **One `.tar.bz2` for each model.** Unpacked are the model file, `voices.bin`, `tokens.txt`, the two English lexicons, `espeak-ng-data/`,
  `LICENSE`, `NOTICE` and `README.md`.
- **All three come from the releases of `kia-salvati/lectrice`,** also the copy of the original model. The app **trusts only the hashes it
  ships with**; a URL may redirect (followed).
- How fast a model usually is on such a phone (file 10 §3.4) stands in the app, too, until this phone has measured its own.

### 3.2 Space check

- Needed free space = **what is left to download + the size on the phone + 200 MB** (to work with): 509 MB for Fast and Small, 934 MB for
  Full quality. Measured with `StorageManager.getAllocatableBytes(uuid of filesDir)`.
- Checked before starting, before resuming, and again if a write fails. Failure → `StorageFull` → a sheet before the start, S3d during the
  download: "Not enough space. The voice needs 934 MB free. Free up space and try again." with the real number.

### 3.3 Download state machine

```mermaid
stateDiagram-v2
  [*] --> Choosing
  Choosing --> WaitingForNetwork: Download (no network / Wi-Fi only on mobile data)
  Choosing --> Downloading: Download
  Choosing --> NoSpace: space check fails
  WaitingForNetwork --> Downloading: network ok
  Downloading --> WaitingForNetwork: network lost
  Downloading --> Paused: Pause
  Paused --> Downloading: Resume
  Downloading --> Retrying: the connection is stuck or breaks off, or a server error
  Retrying --> Downloading
  Retrying --> Failed: 8 tries without a new byte
  Downloading --> Failed: the server has another file, or refuses
  Downloading --> NoSpace: write fails, StorageFull
  NoSpace --> Downloading: Try again (space check passes)
  Failed --> Downloading: Try again
  Downloading --> Installing: last byte in
  Installing --> Ready: checked and unpacked
  Installing --> Failed: another file than expected, or unpacking fails
  Paused --> Choosing: Cancel (parts deleted)
  Downloading --> Choosing: Cancel (parts deleted)
  Ready --> [*]
```

| State | Screen | Copy (first brief §10.1 unless marked new) |
|---|---|---|
| Downloading | S3 | "Downloading the voice" · "Full quality · Kokoro 82M v1.0" · "133 MB of 350 MB · 38 %" · "2.1 MB/s · about 2 min left" |
| WaitingForNetwork | S3b | "Waiting for a network. The download continues on its own." · Wi-Fi only: **new** "Waiting for Wi-Fi. The download starts by itself when you connect." |
| Paused | S3a | "Paused · 133 MB of 350 MB · 38 %" · primary "Resume" |
| Retrying (a connection got stuck or broke off) | S3c | "The download got stuck, or the connection or the server has a problem. Lectrice tries again by itself." |
| Installing | S3 | "Checking and unpacking the voice…" |
| Failed | S3c | another file than expected: "The file from the server isn’t the one this version of Lectrice expects, so it wasn’t installed. Look for a newer version of Lectrice, or pick another voice model."; the connection: "The download stopped: the connection broke off, or the server didn’t send the file. What was loaded is kept, so “Try again” goes on from there."; unpacking: "The download is complete, but installing the voice failed. Try again; it won’t be downloaded again." · each with "Try again" |
| NoSpace | S3d | §3.2 text |
| Ready | S4 | "The voice is ready" · "Fast · Kokoro 82M v1.0" |

A voice that is installed but can't be loaded is told later, where it is needed (file 12 §3.1). **Not built:** a banner for it on S4.

### 3.4 How the bytes move

- `ModelInstaller` (`core:data`) does it while `BackgroundWorkService` runs (file 17 §3.4, type `dataSync`, the N4 notification). It waits
  for a network, or for one that isn't metered when the user chose "Wait for Wi-Fi" or wasn't asked. One download at a time.
- **One archive for each model,** with `HttpURLConnection` (no OkHttp; spec §6.3), following redirects, timeouts 15 s connect / 10 s read.
  At the catalog's size the download is complete, whatever the connection does. A server whose file has another size than expected is
  refused before the first byte.
- It is written to `filesDir/models/.download/<name>.tar.bz2.part`. **Resume:** a `Range: bytes=<partSize>-` header. If the server answers
  `206`, append. If it answers `200` (Range ignored), start from 0.
- After the last byte the SHA-256 of the whole archive is compared with the one in the app. Mismatch → it is deleted. One that was put
  together from several connections is fetched **once more**; one that came whole over one connection is what the server has → Failed
  (`ModelChecksumMismatch`).
- Network errors → the next try after a wait of **1 s**, doubled up to **30 s**; 8 tries in a row without a
  new byte → Failed (`ModelDownloadFailed`), and the part file stays. A 5xx is retried like a network error; a 4xx fails
  at once.
- Progress is published at most every **250 ms**; speed = bytes over the last **5 s**; time left = remaining bytes ÷ speed, shown only
  after 3 s of data ("about 2 min left"; under a minute → "under a minute left").
- The checked archive is unpacked into a folder of its own, which then becomes `filesDir/models/<model id>/`; the `.installed` marker is
  written **last**. Then:
  - if no model is in use, this one is (`activeModelId`);
  - the voice counts as there again: what waited for it goes on (an export, a chapter that is prepared).

### 3.5 Import from a file

- System picker for the `.tar.bz2` of a model, the same file that the download gets.
- It is copied, at most as many bytes as the largest archive has, and **recognised by its SHA-256:** "Checking and installing the file…",
  then "Installing Fast · Kokoro 82M v1.0…". Space: the size on the phone + 200 MB.
- Success → as §3.4's last step, and S4 or back to the model page. A model that is installed already stays as it is: "The Fast voice
  (Kokoro 82M v1.0) is already installed" / "Nothing was changed. Choose it in the list above to use it."
- Failure → nothing stays, and a sheet says "This file isn’t a Lectrice voice model." / "Pick the .tar.bz2 file you downloaded for
  Lectrice. If this is that file, its download may be incomplete: download it again." / "OK" (`ModelChecksumMismatch`), or the text of §3.2
  (`StorageFull`), or "This file couldn’t be opened." (`FileUnreadable`).
- "Cancel" ends an import; nothing of it stays. Import is refused while a download runs (the button is disabled, `fg2`).

### 3.6 Leaving the screen

- The download runs in the work service, so leaving S3 changes nothing. Library then shows, instead of L5, a **progress banner**
  (new): "Downloading the voice · 38 %" with a 4 dp bar and the text button "Details" (→ S3).
- When it finishes while the user is elsewhere: the N4 notification becomes **new** "The voice is ready" (tap → app), the
  banner disappears, the pill's "Voice not installed" state changes to normal.

### 3.7 The sample on S4

- Play → `speak_voice_sample("af_heart")` (core C16). The first call loads the engine (spinner on the play button, then the
  clip plays through a small non-session `AudioTrack`/ExoPlayer instance; it is not a MediaSession item).
- Shows "Heart · American English" and the sample line in Noto Serif italic: "This is how I sound when I read your books
  aloud." (the one fixed sample sentence for every voice and model, core C16).
- The sample is made on demand and then kept on disk (`cacheDir/lectrice/samples/`, C16), so this first play also makes
  the default voice's sample ready for later. No other voice's sample is made after the download (file 16 §3.2 has why).

### 3.8 The card notes

- Each card says, from top to bottom: the name, "Recommended" on Fast, the size of the download; the model and its build; the description
  (§3.1); "Download 140 MB · 169 MB on the phone"; and how fast it is here.
- **The last line** is "Fast enough for 1× on this phone" or "Not always fast enough for 1× on this phone: prepare chapters while
  charging", by what was measured on this phone with that very model, else by the usual number for such a phone (file 16 §3.5).
- The app suggests Fast, and never picks for the user.

## 4. States

| State | What the user sees |
|---|---|
| Empty (no network at all) | S2 works; Download → S3b waiting banner |
| Loading | S3 progress; S4 sample spinner while the engine loads |
| Error | S3c, S3d (above); import error sheet |
| Offline | Same as WaitingForNetwork; import from a file works offline |
| Slow phone | The engine load on S4 may take up to 8 s (spike amber); the play button shows the spinner meanwhile |

## 5. Edge cases

- **App killed / phone restarted mid-download:** the download is there as paused when the app is opened, and "Resume" goes on from the
  same byte.
- **User clears the app's cache:** models live in `filesDir`, untouched. "Clear storage" opens our Storage screen (file 20 §3.3).
- **The user picks another card after a partial download:** each model has a part file of its own; the old one is kept until Cancel or until
  that model is installed (then deleted). Only one download runs at a time.
- **More than one model installed:** onboarding never shows again; Settings decides which one is in use (file 11).
- **A model folder without the `.installed` marker** (crash while unpacking): treated as not installed; what was unpacked halfway is deleted
  at the next app start.
- **Captive portal / HTML page instead of the file:** it has another size than the archive → Failed, before anything is loaded.
- **All three models have the same 28 English voices.** A chosen voice that a model lacks: Heart (file 16 §3.1).

## 6. Where it lives

| Piece | Module | Notes |
|---|---|---|
| `ModelSetupScreen` (S1–S4) + `ModelSetupViewModel` | `feature:settings` | spec §4.1 |
| `VoiceModelRepository` (`statuses`, `download`, `startDownload`, `pauseDownload`, `resumeDownload`, `cancelDownload`, `importArchive`, `use`, `delete`) | `core:model`; `AndroidVoiceModels` in `core:work` | |
| `ModelInstaller`, `ModelSpec` (the list of §3.1), `ModelStore` | `core:data` | the only code that touches the network |
| `BackgroundWorkService`, `WorkCenter` | `core:work` | foreground `dataSync` |
| Engine load | Rust via ffi `reload_engine`, `engine_status` | existing in the spec |
| Sample | ffi `speak_voice_sample` | **new, core C16** |
| Bundle → engine id | `KokoroSettings.variant` | **new, core C11** |
| Model dir without `espeak-ng-data` | `kokoro.rs` | **conditional C6b** (only if the app moves to sherpa-onnx 2.x) |

## 7. Data and persistence

| What | Where |
|---|---|
| Installed models | `filesDir/models/<model id>/` with the marker `.installed` |
| Partial downloads, with the answer about mobile data beside them | `filesDir/models/.download/` |
| `firstRunDone`, `activeModelId`, `notificationAsked` | preferences |
| Auto Backup | models and partial downloads are **excluded** (`dataExtractionRules`) |

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| ~~The user picks fp32 or int8; nothing pre-selected; "Not sure? Pick Full quality."~~ → three models (Fast, Full quality, Small); nothing pre-selected; Fast is recommended | user | 2026-10-23 / 25 |
| "Not now, just read" stays | approved design (S1) | 2026-10-23 |
| ~~Single files~~ → one archive for each model + its hash in the app, on GitHub Releases | spec §6.2; as built | 2026-10-23 / 25 |
| Every model comes from our own releases, also the original one | user | 2026-12-25 |
| Metered network warns, doesn't block | spec §6.3 | 2026-10-23 |
| One more try for an archive that was put together from several connections, then "Try again" | Opus | 2026-10-24 |
| Download progress banner in the Library while it runs elsewhere | Opus (new copy) | 2026-10-24 |
| Wi-Fi-only waiting text | Opus (new copy) | 2026-10-24 |

Open: whether `espeak-ng-data` stays a part of the archives (sherpa 1.13.8) or not (2.0).

## 9. Done when

- [ ] A first start shows S1; "Not now, just read" reaches the Library with L5 and never shows S1 again.
- [ ] S2's button stays disabled until a card is picked; the button text shows the picked size.
- [ ] On mobile data S2b appears; "Wait for Wi-Fi" waits (S3b Wi-Fi text) and starts by itself on Wi-Fi.
- [ ] **Airplane mode mid-download, then off:** the download continues from where it stopped (spec M4 line), checked by
      byte counts in the log.
- [ ] Killing the app mid-download and reopening: the download is paused at the same byte, and "Resume" goes on.
- [ ] A part file with a changed byte: the archive is fetched once more; if that is wrong, too, "Try again" and the reason.
- [ ] With less free space than needed, the real number is said and nothing is downloaded.
- [ ] Import of each of the three archives works offline and ends on S4; another file shows the import error sheet.
- [ ] S4's sample plays; `engine_status()` is `Ready`; the pill no longer says "Voice not installed".
- [ ] No URL, file name or hash mismatch detail beyond names/counts in release logs.

## 10. Design screens

S1, S2, S2s, S2b, S3, S3a, S3b, S3c, S3d, S4, L5, N4.
