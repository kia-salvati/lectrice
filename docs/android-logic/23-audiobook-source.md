# 23 · Play from an audiobook file ("audiobook source")

Status: **decided by Opus 2026-11-13, for the user's review** (the user asked for the feature on 2026-11-13 and said to
build it as recommended without waiting; every open point in §8 has a recommended answer that is followed unless the user
overrules it). UI: option **B** of `design/2026-11-13-audiobook-source-options.html` (picked by Opus, §10; the user may
change it). Build notes: `lectrice-android/docs/progress/F23-audiobook-source.md`. **Built:** sentence mode. **Not built:** chapter mode
(§2 C, §3.4): a file without a Lectrice map is refused.

Change ids: **C35–C39** (file 24 uses C40–C52).

## 1. Goal

A book can be listened to **from an M4B file instead of generated speech**: an audiobook Lectrice made (on this phone or
on the desktop) or one imported from outside (file picker, "Open with", "Share"). Playing from the file costs no CPU for
speech, no heat and no battery beyond decoding AAC (≈ 1–2 % of one core), so a slow phone (S10+ class) plays a whole book
at 2× without "Catching up…", and a book exported on the desktop plays on the phone with the text following along.

**Everything else stays the same:** the reader highlights the sentence being heard, follow-scroll, tap-to-jump,
previous/next sentence, the slider, chapters, speed, the sleep timer, the Listen view, the lock screen and media buttons.

## 2. User flow

**A. An audiobook this phone made (the common case).** Export finishes (E4 "done"). E4 gets one more action:
**"Listen from this file"**. Tapping it links the file to **its** book and switches that book's audio source to it, whichever book
is heard. The file stays where it is (app storage, or `Audiobooks/Lectrice/` after "Save to Audiobooks", which keeps the link because
the app owns that MediaStore entry). Then the page closes:
- In the player sheet, back to the sheet. Playing or paused stays as it was.
- On the page that was opened from the Library (file 10 §3.13), the book is also **listened to:** its reader opens and it plays. A book
  that is read meanwhile gives way as with "Listen to …" and waits for "Go back" (file 25 §3.3).

**B. An audiobook from the desktop (or any Lectrice-made M4B).** The user opens the `.m4b` with Lectrice ("Open with",
"Share", or **Audiobook file (M4B)** in the menu of the library's round button). Lectrice reads the file's **Lectrice map** (§3.1):
- The book is in the library (same PDF SHA-256, or a book whose text the file follows) → linked to it at once; snackbar
  "Linked to “The Long Book”." [Listen]. **"Listen" is a takeover** (file 25 §3.1): it switches that book's source, opens its reader
  and plays it; a book that is read meanwhile reads on until then and waits for "Go back". Linking alone changes nothing that is
  heard.
- The book is not in the library → sheet "This audiobook belongs to another book" / "Open that book’s PDF to read along."
  [Open PDF…] (system picker) · [Not now]. **Not built:** remembering the file; it is added again after the PDF.

**C. A foreign audiobook (no Lectrice map).** It is refused: "This audiobook wasn’t made by Lectrice, so it can’t follow the text.
Playing it comes in a later version." **Not built:** sheet "Which book is this audiobook for?" listing library books, best
chapter-title match first with "Chapters match" under it (§3.6). Picking one links it in **chapter mode** (the text
follows chapters, not sentences; the sheet and Listen view say so). [Cancel] drops it.

**Switching back and forth.** In the player sheet, under Voice, a row **"Audio"** › opens "Listen with" with two choices:
**Made on this phone** · **Audiobook file** (only shown when the book has a linked audiobook), "Use another file…" and "Remove link"
(the file itself is never deleted by this). The pill shows a small `audiobook` mark while the file plays. The sheet belongs to the
heard book, so the source of a book that is only shown can't be changed in its reader.

## 3. Rules & logic

### 3.1 The Lectrice map inside the M4B (C35, C36, C37; shared core)

Every M4B the core exports carries a **Lectrice map**: a top-level ISO BMFF `uuid` box (`ISO/IEC 14496-12 §4.2`, vendor
extension; players skip unknown boxes) appended after the file is assembled, with the extended type
`6c656374-7269-6365-2d6d-61702d763031` (ASCII "lectrice-map-v01") and a UTF-8 JSON payload:

```json
{"format":"lectrice-audiobook","version":1,
 "documentId":"<SHA-256 of the PDF>","cleanerVersion":4,"engineId":"kokoro-v1.0-lectrice-fast-v1","voiceId":"af_heart",
 "speedPercent":150,"readSkipped":false,"range":{"fromSentence":0,"toSentence":708},"sampleRate":24000,
 "durationMs":2146900,
 "sentences":[[0,"9f3a1c22",0],[1,"0b7e4410",3120],...]}
```

- `sentences`: one entry per spoken sentence **in playback order**: `[sentence id, text hash, start ms on the file's
  timeline]`. A sentence ends where the next starts (the last at `durationMs`). Sentences with nothing to say (silent) are
  left out. Start times use the same arithmetic as the chapter marks (`PartStart::mark_ms`, 1× samples ÷ speed, timed
  per part from what earlier parts really hold), so they never drift.
- **Text hash** = FNV-1a 32-bit of the sentence's `spoken_text()` after Unicode lowercasing and collapsing whitespace,
  as 8 hex digits. It identifies a sentence across cleaner versions without putting book text in the file twice.
- Size: ~30 bytes per sentence (≈ 180 KB for an 8-hour book of 6 000 sentences, < 0.1 % of the file).
- **Both shells get it:** the core's `ExportRunner` collects the marks (C35, kept in the export record per part so a
  resumed export has them all) and passes a `LectriceMap` to `AudioExporter::assemble` (C36, port change). The M4B
  adapters call `lectrice_infra::export::mp4_map::append_map` after their own assembly (C37): the desktop's ffmpeg
  exporter and Android's `AndroidExporter`. MP3 exports (desktop) carry no map.
- Records saved before C35 have no marks for their finished parts: an export resumed from such a record gets **no map**
  (logged; the file still plays as a foreign audiobook in chapter mode).

### 3.2 Reading a file (C38, core)

`read_audiobook(path)` (FFI; Kotlin passes `/proc/self/fd/N` for a content URI) walks the top-level boxes without reading
the audio: the `uuid` map (if any), `moov/mvhd` duration, `moov/udta/chpl` chapter marks, `moov/udta/meta/ilst` title,
and checks there is one AAC (`mp4a`) audio track. Results: `AudiobookInfo { map: Option<LectriceMap>, duration_ms,
chapters, title }`, or `AudiobookUnreadable` (not an MP4, no audio track, damaged boxes, map JSON invalid or of a newer
major version; reading stops at 64 MB of boxes outside `mdat`).

### 3.3 Matching the file to a book (C38, core, pure and tested)

`match_audiobook(document, info) -> AudiobookMatch`:

| Case | Result | Timeline |
|---|---|---|
| map present, `documentId` = book, `cleanerVersion` = book's | **Exact** | the map's entries as they are (each hash is checked; a mismatch drops to Remapped) |
| map present, same `documentId`, other cleaner version | **Remapped** if ≥ 90 % of the map's hashes are found in order in the book (monotone greedy walk, window 200 sentences), else **Chapters** | matched sentences keep their times; unmatched ones are left out |
| map present, other `documentId` | `AudiobookOtherBook` (the UI offers to open the right PDF, §2 B) | none |
| no map | **Chapters** when ≥ 50 % of the file's chapter titles match the book's TOC titles (case-, accent- and number-insensitive), else **Chapters** with only the matches found; 0 matches → **Unaligned** | chapter starts ↔ TOC entries |

`AudiobookTimeline` (FFI record): `mode` (Sentences / Chapters / Unaligned), `file_speed_percent` (from the map, else
100), `entries: [{ sentence_id, start_ms, end_ms }]` (sentence mode) or `[{ toc_index, sentence_id, start_ms }]`
(chapter mode), `matched_percent`.

### 3.4 Playing (Android)

**One shared abstraction (file 24 §3.12):** a book has one **audio source** at a time:

| Source | What feeds the player | Producers |
|---|---|---|
| `Generated` ("Made on this phone") | sentence clips: cache → (helper, file 24) → local engine | engine, helper, Prepare |
| `AudiobookFile` | slices of the linked M4B | none: the file is the audio |

In code: `SentenceAudioSource` (core:model) with `GeneratedAudioSource` (today's `speak_sentence` path) and
`AudiobookAudioSource`. `Media3PlaybackController` asks the book's source for each item; nothing else in the player
changes.

**Sentence mode (Exact / Remapped).** The playlist window is the timeline's sentences in order (it replaces the core's
`playback_order` for this book; code/table cues are in the file or not, as exported). Each item's audio = the file
from `start_ms` to `end_ms`, decoded with `MediaExtractor` + `MediaCodec` (AAC → 16-bit PCM, trimmed to the exact
sample) and handed to ExoPlayer as a WAV clip, like a generated one. A reader keeps the extractor open and reads on from
where the last slice ended, so consecutive sentences cost one decode pass (≈ 100× real time on the S10+). No clip is
written to the audio cache.

- **Speed:** the file may have a speed baked in (`file_speed_percent`). The player rate = wanted speed ÷ file speed
  (e.g. 1.5× file, 1.5× wanted → 1.0; 1× wanted → 0.67). The speed control keeps showing the listening speed.
- **Highlight, follow-scroll, jump, prev/next, slider, sleep timer, chapters, lock screen title = sentence:** unchanged,
  because items are still sentences with the same ids.
- **What is read aloud** has no effect in file mode (the file has what it has); the row "Read aloud" says "From the audiobook" and
  is disabled. **Other pauses and switched words** change nothing either: the file has the pauses and the words it was made with, and
  nothing is added between its sentences.
- **The time that is left comes from the file:** from where the current sentence begins in it to its end, or to the end of the chapter, at
  the speed that is set. So it is exact, whatever pauses the file has. A sentence that isn't in the file counts as the next one that is.
  In the Library this holds for the heard book's row; the other rows and the card go by the settings (file 02 §3.3).
- **Voice** row: the same; "Made on this phone" re-enables both.
- **Read-ahead, the governor, Prepare, the helper:** off for a book in file mode (nothing to make). The slow-phone tip
  never shows in file mode; on a slow phone the tip gains "Listen from the audiobook" when the book has one (file 24 §3.6; not
  built).
- A voice model isn't loaded for a book in file mode, and "Use this" (file 16 §3.5) isn't heard.

**Chapter mode (no map, not built).** ExoPlayer plays the file itself (progressive, one `MediaItem` per chapter with
`ClippingConfiguration`), so memory stays flat. The reader highlights the **chapter heading** of the current chapter and
follow-scroll goes to it; prev/next = previous/next chapter; the slider seeks in time; tap-to-jump on a sentence jumps to
its chapter's start. The Listen view shows the chapter title in the current slot. Lock-screen title = chapter title.
**Unaligned:** one item for the whole file; nothing in the text is highlighted; the sheet says "This audiobook can't
follow the text".

### 3.5 Positions

- Sentence mode saves the reading position as today (sentence id), so switching sources keeps the place exactly.
- Chapter mode saves the chapter's first sentence plus a file offset (`audiobookOffsetMs` per book in preferences), so
  re-opening continues mid-chapter in file mode and at the chapter start in generated mode.
- **The source belongs to a book,** and is set for that book by its id. For the heard book it changes in place: nothing is paused, the
  current sentence begins again in the other sound (during a call after the call). For any other book it is only stored and counts as
  soon as that book is heard. A source that was chosen while its book is on its way comes with it.
- Another book, or the phone's own voice, lets go of the file and the phone's decoder.

### 3.6 Linking and storage

- A link = `{ documentId, uri, kind (OwnExport | Imported), mode, fileSpeedPercent, durationMs, matchedPercent,
  linkedAt, fileSize, lastModified }`, kept in `filesDir/lectrice/audiobooks.json` (Kotlin; tiny). One link per book; a
  new link replaces the old one (the old file is not deleted).
- **No copy of an imported file.** Lectrice keeps a persisted read permission (`takePersistableUriPermission`) on the
  user's file. The app's own exports are read by path (app storage) or by the MediaStore URI it created.
- **Where a copy has to be made** (§3.9) it has a name of its own until the file is matched and linked. If the user leaves meanwhile, if it
  doesn't match, or if the app is ended, **nothing of it stays:** it is deleted at once, or at the next start of the app.
- **The timeline** (which sentence is heard when) is made when the link is made and kept in
  `filesDir/lectrice/audiobook-maps/<documentId>.json`: sentence ids, times, and the version of the cleaning rules (`cleanerVersion`)
  of the text it was made for. It is right for that text only: cleaned by other rules, the same number can mean another sentence.
- **It is made again,** without a word, when the book comes into the player and
  - the file's size or last-modified has changed, or
  - the book's text comes from other rules than those of the timeline, or
  - the timeline doesn't say its rules: one of version 0.2, and a new one the first time the book is listened to from the file.

  The link keeps its file, its name and its date. If the book has another file by then, or none, nothing is written.
- Storage screen (file 20): the file's size is not counted (it isn't ours) unless it's an app-storage export (already counted
  under Exports).
- Removing the book from the library for good removes the link (not the file); within the undo time it stays. **Not built:** a
  question before an export that is linked is deleted ("*The Long Book* listens from this file. Delete it anyway?").

### 3.7 Errors

| When | Shown | Then |
|---|---|---|
| Not an M4B / damaged / no audio (`AudiobookUnreadable` 3103) | snackbar "This file isn't an audiobook Lectrice can play." | nothing linked |
| Lectrice map of another book (`AudiobookOtherBook` 3102) | §2 B sheet | open that PDF or not now |
| File gone, permission lost, or a sentence of it can't be decoded, when playing (`FileUnreadable` 4006, `AudiobookUnreadable` 3103) | in the heard book's reader: pill status "File missing" and a banner with "Use this phone’s voice" (file 12 §3.1), which is in the open Listen view, too; Play says so, too. On other screens the small player says "The voice stopped". The export page offers to make the file again; in "Listen with": "File missing", "Find it again…" (picker) | playback stops at the current sentence, no sentence is left out, and the phone's voice never takes over by itself; switching to generated continues from there |
| The file of a book that is **about to take over** is gone | that book comes all the same and stands there with its banner; the one before waits with "Go back" | |
| File changed since linking (size or date), or the book was cleaned anew | matched again silently (§3.6); if the text can't follow the file sentence by sentence any more: as "File missing" | |
| Remapped below 90 % | the link is made, but can't be played: "This audiobook can’t follow the text, so it can’t be played here yet." | |

New registry names (C39): `AudiobookNotLectrice` 3101 (only logged: foreign files are fine), `AudiobookOtherBook` 3102,
`AudiobookUnreadable` 3103. Kotlin `ErrorName` and `ErrorRegistryTest` follow.

### 3.8 Logging

Ids, counts, mode, matched percent, durations, file size; never titles of foreign files' chapters, never the map's
hashes, never sentence text. The lock-screen title rule (sentence text on the lock screen, file 09) is unchanged.

### 3.9 Security

An audiobook file is untrusted input, also when Lectrice's name is on it.

- **Reading (core):** every box size is checked against the file's length without overflow; `moov` ≤ 64 MB, the map
  ≤ 8 MB and ≤ 200 000 sentences, ≤ 255 chapters, the title ≤ 1 KB. A map whose values can't be true (speed outside
  50–300 %, no length, an id twice, start times that go back or past the end) is ignored: the file is then foreign.
- **Playing (Android):** only an AAC track is decoded; a sentence's slice is at most 10 minutes and 20 s of decoding.
- **"Open with" / "Share":** the library asks first ("Link *name*?"). On yes the file is **copied** into app storage
  (≤ 2 GB, leaving 200 MB free) and the copy is what gets matched and played; the sender's URI is never read again and
  no permission on it is kept. Only `content:` URIs of other apps are taken. A file picked in the app's own picker
  keeps its read permission instead (copied only when the provider can't give one).
- **Matching is not proof:** the 32-bit text hash can be forged. A match only turns on follow-along; it must never
  unlock anything else.
- **Privacy of exported files (open):** the map holds the document id (the SHA-256 of the user's PDF) and one hash per
  sentence. Whoever gets a shared M4B can tell which PDF it was made from if they have that PDF. A random id per
  export would stop that but also stop the automatic "which book is this" on import; not decided.

## 4. States (player sheet "Audio" row and pill)

| State | Pill | Sheet "Audio" row |
|---|---|---|
| no link | as today | row hidden |
| linked, generated active | as today | "Made on this phone" selected; "Audiobook file · 2 h 41 min · Heart" |
| file active, sentence mode | `audiobook` mark before the status | "Audiobook file" selected; detail "Text follows each sentence" |
| file active, chapter mode | mark | detail "Text follows chapters" |
| file active, unaligned | mark | detail "Can't follow the text" |
| file missing | "File missing" | warning + "Find it again…" |

## 5. Edge cases

- **Partial export (range):** only that range is in the timeline; at its end the player says "Finished". The book isn't finished by that:
  the Library goes on showing its percent (file 13 §3.4). **Not built:** "End of the audiobook. Continue with Made on this phone?"
  [Continue] (switches source and plays on).
- **Two exports of the same book:** the newest linked one wins; E4's "Listen from this file" on another replaces it.
- **Book re-cleaned (cleaner version bump):** Exact becomes Remapped (or Chapters, §3.7) before the book is heard from the file again
  (§3.6); positions are sentence ids of the new version, as everywhere.
- **Exports made with the speed baked in at 2× and listened at 0.75×:** rate 0.375; Sonic handles it (sounds stretched;
  the sheet shows the file's speed in the detail line "made at 2×").
- **Desktop exports:** identical map, made by the same core; the desktop doesn't play from files in this version.

## 6. Where it lives

| Piece | Where |
|---|---|
| C35 sentence marks in the runner + record | `lectrice-app/src/exports/run.rs`, `lectrice-domain/src/export.rs` |
| C36 `LectriceMap` + text hash + JSON codec; `AudioExporter::assemble(…, map)` | `lectrice-domain/src/audiobook.rs`, `ports.rs` |
| C37 `mp4_map` (append the box; read map, mvhd, chpl, ilst title) | `lectrice-infra/src/export/mp4_map.rs` (pure Rust, no new deps) |
| C38 `match_audiobook` | `lectrice-domain/src/audiobook.rs` |
| C39 registry names | `lectrice-domain/src/error.rs` |
| FFI `read_audiobook(path, document_id)` → `AudiobookTimeline` | `lectrice-android/rust/lectrice-ffi` |
| `SentenceAudioSource`, `AudiobookLinks`, `AudiobookSlicer` (MediaExtractor/MediaCodec) | `core:model`, `core:data`, `core:playback` |
| E4 action, "Audio" row, pill mark, link sheets, import menu | `feature:reader`, `feature:library` (Compose: Fable, from the brief) |

## 7. Data and persistence

`audiobooks.json` (links), `audiobook-maps/<doc>.json` (timelines, each with its `cleanerVersion`), `audiobookOffsetMs` +
`audioSource` per book in the book listening preferences. All excluded from backup like the rest of `filesDir` (file 17).

## 8. Decisions (recommended, followed unless the user overrules)

1. **Map format:** a top-level `uuid` box with JSON, appended (not an `ilst` freeform item): no rewrite of `moov`, any MP4
   tool skips it. ✔
2. **Imported files are not copied** (persisted URI permission). ✔
3. **Foreign files:** supported in chapter mode (attached to a book the user picks). Not built yet.
4. **Switching is never automatic** (the user picks the source). ✔
5. **Desktop playing from files:** not in this version (the desktop makes speech fast enough).
6. **The source is set for a book by its id,** also when another book is heard; "Listen" after linking takes over (2026-12-26), and so
   does "Listen from this file" on the export page from the Library (2026-12-27). ✔

## 9. Done when

- Desktop and phone exports carry the map; `read_audiobook` reads it back (core tests with invented documents).
- On the S10+: export a book, "Listen from this file", the highlight follows each sentence at 1× and 1.5× within one
  sentence for the whole book; prev/next, slider, chapters, sleep timer, lock screen work; CPU well under the generated
  path; a file deleted behind the app's back gives "File missing" without a crash.
- While one book is read, linking a file for another book changes nothing about what is heard; "Listen", and "Listen from this file" on
  the export page from the Library, take over.
- A book with a linked file is cleaned anew: the voice in the file and the highlight are still at the same sentence.
- The time that is left fits the rest of the file, for a file with short pauses and one with long ones, whatever is set.
- The app is left while a shared M4B is matched: the app's storage is as large as before.
- A foreign M4B (made by ffmpeg from invented audio with chapters) links in chapter mode (once that is built).

## 10. Design

Options in `design/2026-11-13-audiobook-source-options.html` (brief `docs/2026-11-13-audiobook-source-brief.md`).
**Picked: B** (see the brief's §5 for why); the user may switch to A or C later.
