# 02 · Library

Status: **decided**.

## 1. Goal

Answer "what was I doing?" at a glance and start listening in one tap: a **Continue card** for the current book, a
**Recent** list that says of every book how far it is read and how long there is to listen, and a round **"Open PDF"** button in the
thumb corner. It is the app's home screen.

## 2. User flow

1. The Library opens after the first run, on every cold start (unless the system restores another screen, file 12), and
   when the user goes back from the reader.
2. **While a book was played** the small player stands at the bottom (file 25 §3.5). That book is the **first row** of Recent,
   with bars that move while the voice is heard, and there is no Continue card.
3. **Continue card** (without the small player, §3.1): tap the round play button → the reader opens **and plays** from the
   saved place. Tap anywhere else on the card → the reader opens at the saved place, without playing.
4. **Recent rows:** tap → the reader opens at that book's saved place (or at the start), paused; while another book is
   listened to, it is only shown and that one reads on (file 25 §3.1). The heard book's own row leads to its sentence, and nothing
   changes for the voice.
5. **Open PDF** (the floating button) → a small menu "PDF book" / "Audiobook file (M4B)" → the system picker. For a PDF the
   import row appears at the top of Recent; whether the book then opens by itself: file 03 §3.4.
6. **Settings** icon (top right) → Settings (file 11).
7. Banners between the header and the card: model not installed (L5, "Download" → S2), download running (file 01 §3.6),
   and any library-level error.
8. System back on the Library leaves the app (no confirmation).

## 3. Rules & logic

### 3.1 What stands on top: the heard book or the Continue card

**With the small player** (the heard book was played):

- No card. The heard book is the first row (below files that are being added), also when it isn't among the books that are
  loaded so far, and it isn't repeated further down. The other rows are in the usual order.
- Its row shows bars instead of "34 %"; the small progress bar under them stays, and shows where the voice is now, and so does the time
  that is left. The bars move only while the voice is heard. They stand still while the book is paused, finished, stopped, preparing or
  in a call; the words for that stand in the small player.
- **Paused in its last sentence the heard book counts as finished** (100 %, no time); while that sentence is read, it doesn't yet. One
  that plays from an audiobook file with only a part of the book isn't finished when the file ends.
- When another book comes to the top ("Go back", or Play on a headset), a user who has scrolled down keeps the rows that he
  sees. At the very top the list stays at the top.
- **After a restart** (file 25 §3.7) the list can be there before the book that was played. Until that one is back there is no card,
  so none is seen for a moment only; its row stands at its usual place. If it can't come back, the card is there.

**Without it,** the Continue card:

- The **most recently opened** document (first of `list_recent`) **that has a saved position** (`lastSentenceId != null`). A
  book that was only opened and not played changes nothing here.
- Its play button always means "listen" and leads to the reader. The card can't pause: it is never there while its book plays.
- If the book is finished at its position (§3.3), the caption reads "Finished · listen again"
  and play starts from the beginning, also after a restart.
- No document with a position → no card; Recent starts right under the header.
- The card's book is **not repeated** in Recent.

### 3.2 Card content

| Line | Content | Rule |
|---|---|---|
| Caption | "Continue listening" | `caption` 500 `fg2` |
| Title | the document title | `title-m`, 2 lines max, ellipsis |
| Location | "Ch. 7 · Long Documents · p. 265" | short chapter label + name + printed page label of the saved sentence (file 07 §3.3); no TOC → "p. 265"; ellipsis only on the name |
| Progress | 4 dp bar + "49 % · 4 h 12 min left"; finished: "100 %" | percent read and time left, to the minute, at the speed and with the pauses that are set (README §4.7) |
| Button | 56 dp round `accent` play | TalkBack: "Play The Long Book from page 265"; finished: "Play The Long Book again" |

The location and the exact time left need the document's TOC and text. The summary list doesn't carry them, so the ViewModel loads
the text of **one book only,** the card's or the heard one's, with `get_document` in the background (it's cached by the core's library
cache) and shows the card with title + percent first, then fills location and time left. The text is kept until another book is on top.
**When the text doesn't come** (its file can't be read, or the book has to be cleaned anew first), the card shows the time that the core
has counted, without a location.

### 3.3 Recent rows

- Source: `list_recent(limit = 20, offset)`, newest `lastOpenedAt` first, **paged 20 at a time** as the user scrolls (the
  next page loads when 5 rows from the end).
- Row (min height 72, divider inset 72): **cover tile** 40 × 56 (§3.4) · title 16/20 500 (1 line) · under it, 14/18 `fg2`, pages · time ·
  opened: "589 pages · 3 h 55 min left · opened yesterday" · right column (`accent`) above a 56 × 4 bar: **"New"**, **"34 %"** or
  **"Finished"**. The heard book: moving bars instead of these words (§3.1).
- **Where the line is too narrow, the date goes first,** then pages and time stand in two lines. A row without a time keeps the date.
- **The time** is how long there is to listen, at the speed that is set, with the pauses and with what is read aloud (README §4.7):

  | The book is | The row says |
  |---|---|
  | new | "about 6 h", "about 45 min", "under a minute": the whole book |
  | begun | "3 h 55 min left", "45 min left", "under a minute left" |
  | finished, or nobody has counted it yet | no time |

  Over an hour it goes in steps of five minutes. Another speed, other pauses or another choice of what is read aloud change all rows at
  once.
- **"Finished"** stands where nothing that is read with the settings of now comes after the saved place (file 13 §3.4). So a book that ends
  in a listing is finished at "Code example.", and for somebody who has code read aloud at the last line of the listing. Somebody in the
  middle of that listing hasn't finished, nor in the middle of footnotes at the end while those are read aloud.
- **A row near the end of its book asks once for the order of what is read,** and once more after another choice of what is read aloud;
  until then the core's word counts, which goes by settings that lead to that place. The voice goes first here, too (next point).
- **A book of an older version is counted once,** by the core, which reads its whole text for that: when its row is seen, while the list
  stands still, one book after the other. **The voice goes first:** while a book is read, others are counted only when at least a minute
  of listening is ready (or the book plays from its audiobook file). What was counted is kept. A book that can't be counted has no time;
  it is asked about once in a run of the app.
- Relative time: port of `formatRelativeTime` ("just now", "2 hours ago", "yesterday", "last week"); `now` is passed in.
- TalkBack row label: "{title}, 34 percent read, 3 hours 55 minutes left, 589 pages, opened yesterday"; "new" or "finished" in place of
  the percent; a new book's time is "about 6 hours long"; after the title of the heard book comes "in the player".
- Long-press on a row (or on the Continue card): the **book sheet** L7 with "Export audiobook" (file 10 §3.13), "Rename…", "Clear
  this book’s audio" and "Remove from library" (file 21). TalkBack: custom actions "Export audiobook" (with a voice installed), "Rename…" and "Remove from library" on every row
  and on the card.

### 3.4 Cover tiles (generated, no core change)

- A rectangle in one of **6 hues** picked by `hash(title) mod 6` (the first brief §9.1 hue pairs, light and dark), with the
  title's initials (first letters of the first two words that start with a letter; one word → its first two letters) in
  Noto Serif 600 at 40 % of the tile height. Radius 8 (row), 12 (bigger uses).
- **Not built:** the same tile as a picture on the lock screen (file 09 §3.3).

### 3.5 The Open PDF button

- 56 dp round `accent` FAB with `note_add`, right 16, bottom 16 + gesture inset, 1 dp `bg` ring, TalkBack "Open PDF". The
  list's bottom padding is 120 dp so the last row clears it, and more where the small player needs it.
- The small player ends 84 dp from the right edge, so the button keeps its place.
- A press opens the menu above the button, a second press or a tap beside it closes it. While the menu is open no book opens
  by itself; a message about an added PDF stands above the menu.
- Always enabled; imports run one at a time (file 03).

### 3.6 Banners (top of the list, margin 0 16 16)

| Condition | Banner | Action |
|---|---|---|
| No bundle installed and no download running | L5 warn: "Voice not installed. You can read now and listen after the download." | "Download" → S2 |
| Download running | **new** "Downloading the voice · 38 %" + 4 dp bar | "Details" → S3 |
| Engine failed to load | err: "The voice couldn't start. Try again, or download it again in Settings." | "Try again" → `reload_engine` |

At most one banner shows, in this order of importance: engine failed > download running > not installed.

### 3.7 Questions and snackbars

- **A file from another app** is asked about here, whatever screen was open: 'Import "{file}"?' or 'Link "{file}"?' (file 03
  §3.5, file 23 §2).
- **Before a removal** the question says "The voice stops reading it." exactly while that book is listened to (file 21 §3.1).
- The Library's own snackbars ("Removed …" with Undo, "Renamed to …", a book that is gone or damaged, an audiobook that was
  linked) stand above the round button.

## 4. States

| State | What shows |
|---|---|
| **Empty** (no documents) | L2: header, centred "Open a PDF to start listening" / "Lectrice cleans up the text and reads it aloud with a voice that runs on this phone. Nothing leaves your device, unless you pair your own computer." / "PDFs with a text layer, up to 200 MB", and the FAB. It scrolls when it doesn't fit, and its last line comes free of the FAB |
| **Loading** | first page of `list_recent`: nothing for 150 ms, then 3 placeholder rows (`bg2` blocks, no shimmer under reduced motion) |
| **Importing** | L3 / L3b row first under Recent (file 03) |
| **Error** loading the list | inline err banner "Something went wrong." + "Try again" (`StorageFailed` / `Internal`) |
| **Offline** | no difference (the library is local) |
| **200 % font** (R12b) | the card stacks its play button under the text; in the rows "34 %" and its bar move under the facts, and the rows grow; the FAB stays 56 dp |

## 5. Edge cases

- **A book's position is beyond its sentence count** (re-cleaned with fewer sentences): the core already drops it
  (`merged_with_saved`); the book shows "New" and isn't on the card.
- **Two books opened within the same second:** order by `lastOpenedAt`, then by id (stable).
- **Very long titles:** card 2 lines, rows 1 line, ellipsis; TalkBack reads the whole title.
- **A book whose `get_document` fails** (file missing): the card hides its location line; tapping it shows the reader's
  error (file 12, `DocumentNotFound`).
- **The heard book is removed:** its row and the small player go at once; the card is there again for the next book.
- **A book is removed on another page** (Storage): it isn't in the list, also when that was read before or is being read just then.
- **Returning from the reader:** the list reloads page 1 (positions and order changed); scroll position resets to the top.
- **Process death:** the Library rebuilds from `list_recent`; if a book had been played, it comes back, paused, with the small player
  (§3.1).

## 6. Where it lives

| Piece | Module |
|---|---|
| `LibraryScreen`, `ContinueCard`, `RecentRow`, `CoverTile`, `StatusBanner` | `feature:library` (screen) and `core:designsystem` (components) |
| `LibraryViewModel` (state: card or heard book, rows, paging, banner, importing rows) | `feature:library` |
| `LibraryRepository` (`listRecent(limit, offset)`, `importPdf`, `overview(id)`, `getDocument(id)`) | `core:model` interface, `core:data` implementation |
| Engine and install state; which book is heard | `VoiceAvailability.state`; `PlaybackController.state` |
| Where a book stands (`BookProgress`), the time in words (`RoughTime`), which books still have to be counted (`UncountedBooks`) | `core:model` |
| Core calls | `list_recent` (each book with `reading`, C54), `document_overview` (counts it), `get_document`; the remove flow's calls are in file 21 (C28) |
| Book sheet, remove confirm, undo snackbar | file 21 |

## 7. Data and persistence

Everything comes from the core (`meta.json`: `addedAt`, `lastOpenedAt`, `lastSentenceId`; how much there is to read: `length.json`
beside the book). The speed, the pauses and what is read aloud, by which the time goes, come from the settings (file 16).

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Option 1's library in Quiet's style with Quiet's round FAB, Continue card with the 3 dp accent bar | user (approved v2) | 2026-10-23 |
| Generated cover tiles (no page render) | approved design (first brief Q5 drawn as tiles) | 2026-10-23 |
| Card = most recent book with a position; not repeated in Recent | Opus | 2026-10-24 |
| ~~Card play toggles playback when that book is already playing~~ → while the small player is there, no card; the heard book is the first row, with moving bars | user (design option A) | 2026-12-25 |
| "Finished · listen again" caption | Opus (new copy) | 2026-10-24 |
| ~~Rows: "Continue · 34 %", "Start"~~ → "New", "34 %", "Finished", and how long is left in every book | user (design option A) | 2026-12-25 |
| Over an hour in steps of five minutes; the date is the first to go in a narrow row | Opus | 2026-12-28 |
| Long-press a row / the card → book sheet with "Remove from library" (file 21) | user (feature in v1) + Opus (placement) | 2026-10-24 |

No open questions.

## 9. Done when

- [ ] With books and nothing played: the card shows the most recent started book; the play button starts it playing in the
      reader; the body opens it paused.
- [ ] After Play and back: no card, the heard book is the first row, also when it isn't among the first 20; its bars move only
      while the voice is heard.
- [ ] Play on a headset while the list is scrolled down: the rows on the screen stay where they are.
- [ ] Android ends the process after Play, the app comes back in the Library: no card is seen before the small player is there.
- [ ] A book removed in Storage isn't in the list when the user comes back.
- [ ] Recent pages in 20 at a time with no jank on a 60-book library (generated test data).
- [ ] A library of version 0.2 with many books: the times come one after the other where the list stands still, scrolling stays smooth, and
      a book that is read meanwhile has no gap, also on a slow phone.
- [ ] Another speed or other pauses in Settings: every row has another time when the user comes back.
- [ ] A book is heard to its end, then the app is started again: its row says "Finished", or the card "Finished · listen again".
- [ ] Empty library shows L2; the FAB opens the picker.
- [ ] L5 shows without a model; the download banner replaces it while downloading.
- [ ] Light, dark and black match L1 / L1-dark / L1-black; 360 dp matches L1-light-360; 200 % matches R12b.
- [ ] TalkBack reads every row and the card button with the labels above.
- [ ] Long-press a row → L7; Remove → the row goes with the undo snackbar (file 21 §9).
- [ ] No document title or file name in release logs.

## 10. Design screens

L1, L2, L3, L3b, L4, L5, L6, R12b. New, needs a design pass: L7, L7c, L7u (file 21).
