# 13 · Reading position and progress

Status: **decided**.

## 1. Goal

Never lose the user's place: save the current sentence often and cheaply, reopen every book where it was left, and show
honest progress (percent read, time left) in the Library, the player and the Listen view.

## 2. User flow

1. The user listens, taps a sentence, jumps by chapter or slider: the place follows.
2. They leave (back, home, lock, kill): the place is already saved.
3. Library: the Continue card says "49 % · 4 h 12 min left"; the rows say "New", "34 %" or "Finished", and how long is left.
4. Opening the book, "Listen to …", "Go back" (file 25) or media "play" after the app was killed resumes at the newest place.
5. At the end of the book: "Finished"; play starts again from the beginning, also after a restart.

## 3. Rules & logic

### 3.1 What a position is

- One **sentence id** per document (`meta.json` `lastSentenceId`), the same as on the desktop. Not a scroll offset, not a
  time.
- The current sentence = the one the player is on (`onMediaItemTransition`), or the one the user tapped/jumped to while
  paused.
- With it goes the time when the place was last **heard**. It is empty when the user only moved there in silence. From it comes the
  short step back after a pause of 5 minutes or more, also over a restart and also from the small player and the lock screen.
- **Only the heard book has its place saved** (file 25 §1), by the player, on whichever screen the user is. Opening, scrolling or
  looking around in a book that is only shown never changes its place.

### 3.2 When it's saved (`save_position(docId, sentenceId)`, off the main thread)

| Event | Save |
|---|---|
| The current sentence changes while playing | as soon as the sentence starts, at most once every **1 s** (then the last id is saved), never the same id twice (changed 2026-12-20: with 5 s a kill could restart one sentence early) |
| Tap-to-jump, chapter / section / slider jump while paused | at once |
| Pause, stop, sleep-timer stop, audio-focus loss | at once |
| App goes to the background (`ON_STOP`) | at once (flush the pending debounce) |
| Another book becomes the heard one: it is opened while this one is at rest, or it takes over | the old book at once, with the sentence that was heard last |
| The heard book, or one that has just given way, is about to be removed | at once, and **the removal waits until it is written**: a late write can't bring a removed book back |
| A phone call begins | at once, with the moment when the sound stopped |
| Reader opened without playing or tapping | nothing (opening doesn't move the place) |

- One write at a time, so an older place never lands after a newer one, and each book keeps its own.
- The core writes atomically (temp + rename), so a crash never corrupts `meta.json`.
- A failed save (`StorageFull`, `StorageFailed`) is kept and retried at the next event. The user is told once, on any screen (file 25
  §3.6): "Your place isn’t being saved…". The message comes again only after a save had worked in between.
- At most 1 s of skipping can be lost if the process is killed while playing.

### 3.3 Progress numbers (README §4.7)

- **Percent read** = `round((lastSentenceId + 1) ÷ sentenceCount × 100)`. Before the last sentence it is at most 99, so a book with a few
  sentences left never looks finished. `null` (never started) → "New". (Sentence ids count cues too; small skew, same as the web.)
- **Time left in the book** = what is read from the start of the current sentence to the end, with the pauses, at the speed that is set
  → "4 h 12 min left" (format: "under a minute left", "{m} min left", "{h} h {mm} min left" with the minutes not zero-padded on the
  phone, as the mockup: "4 h 5 min"). It follows the speed, the pauses and what is read aloud at once.
- **Chapter percent / time left in the chapter:** file 07 §3.2.
- **New, started or finished** is said by one rule (`BookProgress`) for the rows and the card of the Library and for the player's
  percent. The Library shows the time that is left for every book (file 02 §3.3).

### 3.4 Finished

- A book is **finished** when the player reaches `STATE_ENDED` after the last playable sentence; the position saved is that
  last sentence. **It stands at 100 %, also when lines that aren't read come after it** (code, a caption, footnotes that are off).
- **By its saved place** a book is finished when nothing that is read with the settings of now comes after that place (examples: file 02
  §3.3). So a book that was paused in its last sentence counts as finished in the Library, too. While that sentence is being read, it isn't
  finished yet. Switching "Read footnotes aloud" or "Read code & tables aloud" on can make a book unfinished again; Play then goes on at
  its place.
- **An audiobook file that has only a part of the book** can end before the book does. The book isn't finished then: the Library goes on
  showing its percent.
- Status "Finished · play to start over"; play → the first playable sentence (position saved at once). **This holds also after a restart,**
  for Play in the reader, on the card, in the small player and on a headset. A book that comes back with "Go back" after its end is
  Finished as well.
- Library: the row says "Finished", the card "Finished · listen again" (file 02).
- Tapping any sentence of a finished book just moves the place there (not finished any more).

### 3.5 The newest place

- `get_document` returns `lastSentenceId`; the reader scrolls it to 35 % (file 04).
- A document in the memory can be older than the place: the book was heard since, a backup was restored, the text was made anew. So
  **the player asks for the newest place** whenever a book comes in: the one that isn't written yet; else what the core says now;
  else what the document says. It builds its window around it (file 09).
- A sentence that is pressed in a book that isn't heard yet is a jump from its newest place: "Back to p. …" leads there, as after
  every jump of more than five sentences.
- If the saved sentence isn't playable in the current order (e.g. a code sentence while "Read code" is off), the player
  starts at the next playable one (core start rule); the highlight shows that one. If nothing that is read comes after the saved place, the
  book stands at its last sentence, finished. Only somebody who was listening behind it, in footnotes that were switched off meanwhile,
  hears that sentence once more first.
- `null` → the first playable sentence; the reader opens at the top.

### 3.6 Re-cleaned books

When the cleaner version rises, or a damaged book is repaired by adding its PDF again, the core makes the text anew and **moves the
place, the bookmarks and the notes to their sentences**. A place that can't be found any more is dropped (the book shows "New").

If that book is being read meanwhile, the player goes on at its sentence. Only when the number of that sentence means other words, or
the same words on another page, in the new text, it takes the place that the core has moved. The place is then written with the new
number at once (file 03 §3.4).

### 3.7 Speed and pauses

One speed and one choice of the pauses for all books (file 16 §3.3, §3.6), so "time left" uses what is set now.

## 4. States

| State | Shown |
|---|---|
| Never started | "New" and how long the book is (rows), no Continue card |
| In progress | percent + time left |
| Finished | "Finished" (rows), "Finished · listen again" (card); no time |
| Save failing | the message of §3.2, once; logged |
| Offline | no difference |

## 5. Edge cases

- **Two devices** (desktop and phone): positions are per device; no sync (no server, user decision). A backup carries them over.
- **A backup is restored while books are open:** the heard book keeps its place and reads on, and a book that is only shown keeps its
  place, too. For all other books the newer place counts. What the backup says of the settings counts from the next sentence on, the speed
  at once.
- **After a restore every open book shows its new name:** on its page, in the player, on the lock screen, in "Go back", and also when it was
  just on its way into the player.
- **The same book opened again after "already in library":** resumes.
- **"Go back" after a takeover** (file 25 §3.3): both books start where they were heard last, not where their readers were opened.
- **Clock changes** (time zones): `lastOpenedAt` comes from the core clock (UTC); ordering stays correct.
- **Rapid jumps** (slider scrubbing): only the release jumps; one save.
- **Kill within 1 s of the last save:** the previous saved id stays.
- **A position past the end** (corrupt file): the core filters it (`< sentenceCount`).

## 6. Where it lives

| Piece | Module |
|---|---|
| Paced saver, the newest place: `PositionSaver` · when the place was heard, step back, the way back after a jump: `PlaceMemory` | `core:model`, used by the player only |
| Flush when the app leaves the screen | `app` (`MainActivity.onStop`) |
| Where a book stands: `BookProgress` · the time that is left, with the pauses: `ReadingLength`, `PlaybackOrder.secondsLeft`, from an audiobook file `FileTimes` · the words for it: `Progress.formatTimeLeft`, in lists `RoughTime` | `core:model` |
| Core | `save_position`, `get_document` (`lastSentenceId`), `list_recent`, `document_overview` (both with `reading`: how much is left, and whether the book is finished) |

## 7. Data and persistence

Core `library/<docId>/meta.json`: `{ addedAt, lastOpenedAt, lastSentenceId, listenedAt, … }`. DataStore: `lastPlayedDocumentId`
(file 09).

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Save the reading position; recent documents show progress + Continue | user | 2026-10-21 |
| Save when a sentence starts, at most once a second while playing (was: every 5 s until 2026-12-20), save at once on pause/stop/background | spec §7.2 (proposed there, kept) | 2026-10-23 |
| Opening a book doesn't move its place | Opus | 2026-10-24 |
| Only the player saves places, for the heard book; a removal waits for the write | Opus | 2026-12-26 |
| Finished = ended after the last sentence; play restarts | Opus (web behaviour) | 2026-10-24 |
| 100 % only at the last sentence; the saved place says whether a book is finished, so that also a restart knows it; it goes by what is read aloud now | Opus | 2026-12-28 / 29 |

## 9. Done when

- [ ] Play 30 s, kill the app (`adb shell am kill`): reopening resumes at the sentence that was playing.
- [ ] Pause, tap a sentence, background the app, kill it: reopening is at the tapped sentence.
- [ ] Look around in another book while one is read, in any way but "Listen to": its place stays what it was.
- [ ] Take over and go back, twice: each book goes on where it was heard last.
- [ ] Library percentages match `BookProgress` (JVM tests on invented numbers); a book of 1,000 sentences with three left says 99 %.
- [ ] A finished book shows "Finished" and play starts at the top; the same after a restart, from the small player and a headset.
- [ ] A book that ends with a code listing or a caption stands at 100 % at its end.
- [ ] The time in the row of the heard book and the one in its reader fit each other.
- [ ] No sentence text in the save log lines (ids only).

## 10. Design screens

L1 (card and rows), R4 (slider and times), R13 (chapter progress).
