# 21 · Remove a book from the library

Status: **decided** (user 2026-10-24: "Remove from library" is in v1; this replaces the earlier "no delete in v1").
Needs core C28.

## 1. Goal

Let the user take a book off the phone in two taps, see what it frees, change their mind for a few seconds, and never lose
an audiobook they exported by accident. Everything the book left behind goes with it: the cleaned text, the PDF copy, its
audio cache and its reading place.

## 2. User flow

1. **Library:** long-press a Recent row or the Continue card → the **book sheet** (L7): the cover tile, title, "PDF and text
   16 MB · audio 212 MB", and the rows "Export audiobook" (file 10 §3.13), "Rename…", "Clear this book’s audio · 212 MB" and
   **"Remove from library"** (`errFg`, `delete` icon). TalkBack: custom action "Remove from library" on each row and on the card (no
   long-press needed).
2. **Settings → Storage → Books:** tap a book → a sheet with the last two rows (T3b, file 20). This is the visible path for people who
   never long-press. **From there a book goes for good, without Undo** (§3.3).
3. Not offered in the reader or the player sheet (a destructive action doesn't sit next to "Library" while listening; the
   reading-app pattern is to remove from the library list).
4. Tap "Remove from library" → the **confirm dialog** (L7c).
5. Confirm → the dialog and sheet close, the book's row disappears at once (and the small player, if it was the heard book), and
   a **snackbar** (L7u): "Removed “The Long Book”." + **Undo** (8 s, file 12's snackbar rule for an action). After a second book
   within that time: "Removed 2 books." + "Undo all".
6. Undo → the row comes back in its place; nothing was deleted. The voice doesn't come back. No undo → the book is deleted for good
   (§3.3).

## 3. Rules & logic

### 3.1 The confirm dialog (L7c)

- Title "Remove “The Long Book”?"
- Body "This removes the book with its reading place, its bookmarks and notes, any name you gave it and its audio from this phone, and
  frees about {n}. You can open the PDF again later." where n = library bytes + cache bytes of that book
  (`storage_usage().documents[]`, C15/C28). In Storage, where there is no Undo, the last sentence is "This can’t be undone, but you
  can open the PDF again later."
- Extra lines, only when they apply, in both questions:
  - An unfinished export of this book: "Its export in progress is cancelled."
  - **"The voice stops reading it."** exactly while this book is listened to (file 25 §1): it plays, prepares its next sentence, is in
    a call, or waits for a note or a voice sample, which its removal ends for good. Not when it is paused, finished or stopped, and
    not for a book that waits for "Go back": the voice that is heard is another book's. The line comes and goes while the question is
    open.
- **Exported audiobooks** of this book that live in Lectrice (file 20 §3.4): in the Library's question a checkbox row, **unchecked** by
  default (in Storage they always stay, and the question says so, file 20 §3.5):
  "Also delete its exported audiobook (231 MB)" (plural "…its 2 exported audiobooks (462 MB)") with the note "Otherwise it stays in
  Lectrice, under Settings → Storage.". Default keep: they
  are the user's finished files. Files saved to Audiobooks are never touched and not mentioned (they're outside Lectrice).
- Buttons "Cancel" · "Remove" (`errFg`).

### 3.2 What happens on confirm (soft remove)

1. **The player lets go of this book, and only of this one:**
   - It is the heard book: its place is saved (file 13), the voice stops, the media session clears its item, the notification goes,
     read-ahead stops, the sleep timer goes off. Another book that is just about to take over comes all the same, and the timer goes
     on with it.
   - It waits for "Go back": the message goes, there is no way back. It is on its way into the player: it doesn't come.
   - Another book that is heard reads on without a gap.
2. **The removal waits until the last place of the book is written** (file 13 §3.2).
3. Core `remove_document(docId)` (C28): marks the book **removed** (`removedAt` in `meta.json`). From then on `list_recent`
   and the storage numbers skip it; `get_document` returns `DocumentNotFound`; nothing is deleted yet. An update of its text is
   cancelled.
4. The player lets go once more: a headset's button can have brought the book back meanwhile.
5. Its reader and its export page (file 10 §3.13) close, if they are open; a page above them (Storage) stays.
6. Kotlin keeps `{ docId, title, deleteExports, canComeBack }` in memory, and the Library shows the snackbar for those that can come
   back.

An unfinished export of the book runs on until the purge.

### 3.3 Purge (the real delete)

Runs when the 8 seconds are over or when the app goes to the background (`onStop`), whichever is first. Another book that is removed in
the Library within the time gives all of them the full 8 seconds again; each keeps its own answer about its audiobooks.

**A book that is removed in Storage** can't come back, and only that book goes. It is deleted at once, unless a book that was removed
in the Library can still be brought back: the core deletes all removed books together, so the one from Storage, which is hidden at once,
waits and is deleted with the others, or as soon as "Undo" has brought them back. It doesn't give them more time, and "Undo" neither
names it nor brings it back.

Core `purge_removed_documents(delete_exports_for: [docId] or [])` (C28) deletes, in this order:

| What | Where | Rule |
|---|---|---|
| Unfinished exports of the book | records + `exports/parts/<exportId>/` | cancelled (parts deleted), records dropped |
| Exported files in Lectrice | `exports/<docId>/*.m4b` + records | **only if the checkbox was ticked**; else kept, and their records keep the title so T3 still lists them |
| Audio cache | `cacheDir/lectrice/audio/<docId>/` (every cleaner version, engine, voice) | `AudioRetention::remove_document` (C28) |
| Library | `library/<docId>/` (`original.pdf`, `document.json`, `meta.json` incl. the position) | the folder, `meta.json` first (so a crash halfway leaves no half-listed book) |

Kotlin then deletes the book's Android-only leftovers: what the settings hold for it (its audio source, that the slow-phone tip was
shown), its Prepare range (file 14), and its audiobook link (file 23). If the media-resumption entry (file 09
§3.9) points at this book, it's cleared: the same PDF added again has the same id and must not begin to play by itself.

**Process death between confirm and purge:** the book is still marked removed in `meta.json`, so it stays hidden; the core
purges every removed book at the next `open` (startup). Exports are then kept (the checkbox choice was only in memory; the
safe default).

### 3.4 Undo

`restore_document(docId)` (C28) clears `removedAt`, for all the books in the snackbar. Each row comes back at its `lastOpenedAt` place;
the Continue card is recomputed. The book is as it was, but not heard: the voice, the small player and the lock-screen card don't
come back, and its reader stays closed.

### 3.5 Opening the same PDF again

- During the undo window: the import finds the id (same SHA-256) **removed but not purged** → the core restores it (no
  re-cleaning), and it leaves the snackbar and won't be purged; its settings and its audiobook stay. Other books in the snackbar keep
  their way back.
- After the purge: an ordinary first import (file 03); the reading place is gone; kept exports of that book show again in
  its export page (records are keyed by document id).

## 4. States

| State | Shown |
|---|---|
| Sheet loading sizes | "…" in the meta line until `storage_usage` answers |
| Removing | instant (soft remove); no spinner |
| Purge fails (I/O) | silent for the user (the book is already gone from the list); logged `StorageFailed`; retried at next start |
| Error on soft remove | snackbar with the registry text; the row stays |
| Offline | no difference |

## 5. Edge cases

- **Removing the book shown on the Continue card:** the card moves to the next most recent book with a position (file 02).
- **The last book:** the Library shows L2 (empty) under the snackbar.
- **Removing while the book's audio is being made** (read-ahead or export): the current synthesis finishes; its clip `put`
  is dropped by the core for a removed document (C28).
- **Two removes within 8 s:** both can be brought back ("Undo all"), for 8 s from the second.
- **Removing another book than the heard one:** the voice doesn't notice.
- **The message with "Go back" is there at the same time** (file 25 §3.6): the snackbar with Undo goes first. "Go back" waits behind it
  without losing time.
- **One book is removed in the Library, then another one in Storage, and back:** the snackbar names only the first one and brings only
  that one back, within its own 8 s.
- **Opened from Android's "Clear storage" (T3, file 20):** as in Storage: only its own book goes, without Undo.
- **A cleaner-version re-clean was pending for that book:** irrelevant; it's deleted.

## 6. Where it lives

| Piece | Module |
|---|---|
| Book sheet (L7, T3b), confirm dialog, undo snackbar | `core:designsystem` (components), `feature:library` and `feature:settings` (hosts) |
| `RemovalController` (soft remove → undo window → purge, Android leftovers), one for the whole app | `core:model` |
| The player lets go of the book and its place is written: `PlaybackController.stopFor` | `core:playback` |
| The reader and the export page of a removed book close | `app` (`OpenScreens`, `Navigator`) |
| Core | **new C28** `remove_document`, `restore_document`, `purge_removed_documents`, `clear_document_audio` |

## 7. Data and persistence

- `meta.json` gains `removedAt: Timestamp | null` (C28; serde default null).
- Nothing in DataStore for the undo window (in memory only; §3.3 covers process death).

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| "Remove from library" in v1 | user | 2026-10-24 |
| Offered by long-press (Library), TalkBack action, and Settings → Storage; not in the reader | Opus | 2026-10-24 |
| Deletes the cleaned text, PDF copy, audio cache and reading place; exported files **kept by default** (checkbox to delete) | user (default keep) + Opus | 2026-10-24 |
| Soft remove + 8 s undo snackbar, purge after | Opus | 2026-10-24 |
| Playing → stops, and the question says so; unfinished export → cancelled at purge | Opus | 2026-10-24 / 2026-12-26 |
| ~~A second removal purges the first book~~ → all of them can be brought back for 8 s from the last one | Opus | 2026-12-23 |
| ~~A removal in Storage purges all removed books~~ → only its own book goes for good | Opus | 2026-12-27 |

No open questions.

## 9. Done when

- [ ] Long-press a row → sheet → Remove → confirm: the row goes, the snackbar shows; Undo brings it back with its place.
- [ ] Without Undo: `library/<docId>/` and its audio folder are gone; T3's numbers drop by the shown amount (± 1 %).
- [ ] Exports are kept unless the checkbox is ticked; saved-to-Audiobooks files are never touched.
- [ ] Removing the playing book stops playback, clears the notification and takes the small player away; Undo brings the book without
      its voice; removing a book mid-export cancels it at purge.
- [ ] The line "The voice stops reading it." is there exactly while the book is listened to, also when that changes under the question.
- [ ] Removing another book while one is read: no gap.
- [ ] Removing a book in Storage right after another one in the Library: Undo still brings the first one back; the second one is
      deleted.
- [ ] Killing the app inside the undo window: the book stays hidden and is purged at the next start.
- [ ] TalkBack: "Remove from library" is reachable as a custom action on every row.
- [ ] No title in logs (the document id hash only).

## 10. Design screens

**New, needs a design pass (Opus brief → Fable, Quiet v2 style):** L7 (book sheet from a long-press), L7c (confirm dialog,
with and without the export checkbox and the line about the voice), L7u (undo snackbar over the Library). T3b is the same
sheet drawn in file 20.
