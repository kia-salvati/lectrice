# Lectrice: back button, Settings button, bookmark sign and notes, spec (2026-12-24)

Status: **draft, nothing is picked and nothing is built.** Screens and choices: `design/2026-12-24-reader-corner-buttons-and-notes.html` (names
like "B2.1 A"). This spec describes the recommended options; §11 says what changes with another pick.
It continues `docs/2026-12-23-quality-of-life-spec.md` ("QoL"), whose §11 (bookmarks) and §14 (backup) it changes.
Code read on 2026-12-24: `lectrice-core-features` (core, page), `lectrice-android-features`. Marks: **(target)** not measured, **(to check)** not tried.

## 0. The wishes, and what the code does today

| Wish (user, Windows test, 2026-12-24) | Today |
|---|---|
| A bookmark on each line that is being read, easy to use, with a note | Key B and "Bookmark" in the ⋯ panel save the current sentence. A saved one gets a mark that can't be pressed. A bookmark can have a *name* of 100 characters, given in the list only. |
| A back button, always at the top left, to the main page | The way back exists, but it is called **"Open another PDF…"** and stands at the end of the ⋯ panel (`BookFooter` calls `onBack`). Nobody can guess that. |
| A Settings button, top right or bottom left | "Settings" in the library header; in a book "Settings…" in the ⋯ panel, or Ctrl+, |

**No version with bookmarks or backups was ever released** (core 0.5.0, desktop 0.3.0 and Android 0.2.0 are unreleased). So the saved format can
still change without a migration; only the test builds of rounds 12–14 have bookmark names (§5.2).

## 1. The strip at the top of the reader (B1.1 A, B1.2 A, B2.1 A)

**Look.** A strip over the whole window, 3rem high, in the colour of the page, without a line; under it the text fades over about 14 px. Left: arrow and
"Library". Right: a gear. Nothing else in it, except "Chapters" (below). Muted colour, a quiet background when pointed at or focused.

**Behaviour**
- Always there while a book is open: also while it scrolls, plays, opens ("Opening document…", "Updating this book…") and when it can't be opened.
- "Library" does exactly what "Open another PDF…" does today: reading stops, the place is saved, the library opens. No question. An export goes on. While a book is
  updated it cancels the update, like "Cancel" there. An open note is saved first (§3).
- The gear opens Settings over the book, as "Settings…" does today; playback goes on. Tooltip "Settings (Ctrl ,)".
- The strip has its own room, so it never covers text. Text scrolls away under it, as it does at the edge of the window today.
- **With the chapter list open** the list begins under the strip. "Library" doesn't move by a pixel when the list opens or closes.
- **With the list closed** in a wide window, today's tab "Chapters" (`ChaptersRailHandle`, fixed at the top left) would be in the way. It becomes a second button in the strip, right
  of "Library", with the same function. The list button in the pill stays.
- "Library" and the gear fit side by side from 320 px on, also at 200 % zoom of the page. "Chapters" only exists in windows of 1,200 px and more, as the tab today.
- Browser page (no desktop shell): "Library" yes, gear no, because it has no settings.

**What it touches** (each must be checked in the same step)

| Part | Change |
|---|---|
| `styles/tokens.css` | `--strip-height: 3rem` (2.5rem at `LOW_SCREEN_QUERY`), a `z-index` above the text and under dialogs |
| `ReaderPage.module.css` `.banners` (sticky, top 0) | strip and banners in one sticky box, the banner under the strip |
| `ChaptersRail.module.css` | `top: var(--strip-height)`; `.handle` goes |
| `ToastCard.module.css` `.top` (top 1rem) | under the strip |
| `PlayerPopover.tsx` (height `100dvh − 6rem`) | less the strip, so the panel never reaches it |
| `useFollowScroll` `TOP_CLEARANCE_SHARE` (15 % of the height) | at least the strip plus one line; in a window 300 px high 15 % is less than the strip |
| page root | `scroll-padding-top`, so something focused with Tab never stops under the strip |
| Page viewer, figure viewer, dialogs | nothing: they cover the strip and have their own way out |

**Keys.** "Library" is the first Tab stop of the reader, then "Chapters", then the gear. No new key: Esc closes panels and must not leave the book by accident, and
Alt+← stays "back after a jump" (with nothing to go back to it does nothing, as today). The web view's own "Back" in the right-click menu stays as it is.

**Phone:** nothing changes. It has the system's Back and "Library" in the player sheet.

## 2. The ⋯ panel without its footer (B2.2 A)

- "Open another PDF…" and "Settings…" go. In the desktop app the footer goes with them, and with it the rule that keeps it in view in low windows (`footerScrolls`).
- `extraActions` also holds **`PhoneMakingLine`** ("making audio for a phone"). That line must stay: last line of the panel, only while it happens.
- Browser page: "Keys…" stays, as the only button there.
- Texts that name the old buttons: README, `docs/android-logic` mentions, black-box scripts of the desktop **(to check)**.

## 3. The bookmark sign (B3)

**States:** empty outline (this sentence is not saved), filled (saved), filled with two lines (saved, with a note). Never by colour alone: outline against filled, lines against none.

**Where** (B3.1 A): in the right margin, level with the line in which the sentence begins, in the column where saved marks already are. It is part of the layout of the block, not
an overlay, so it moves with the text and can't lag behind.

| Case | Rule |
|---|---|
| The sentence changes | the sign is at the new sentence in the same frame as the highlight; no animation |
| Paused, preparing, finished | the sign stays at the current sentence |
| The reader scrolled away | the sign stays with its sentence; it doesn't follow the eye |
| Heading, list, note, footnote | same column, whatever the text's indent |
| Two sentences begin in one line | the saved mark keeps its place, the sign of the current sentence stands right of it |
| Code or table (one box) | one sign at the top right of the box: the state of the sentence being read there. When it isn't being read: filled if any of its sentences is saved |
| Letters at 200 % | the sign keeps its size, in the middle of the first line's height |
| Narrow (720 px or less) | there is no margin today and saved marks stand *in* the text. The text now keeps 44 px free on the right (28 px more than today), always, so nothing jumps. Saved marks move there too. The page number stays in the text. |

- Pressing area 32 × 32 px on the computer. Where two signs share a line on a narrow window it is about 20 px each; the key B and the panel's button do the same.
- `content-visibility` clips what leaves a block: the 44 px must be padding of `.block`, not of the article.
- Only the active block draws again when the sentence changes, as today. `marksByBlock` gets the note state into its string, or a new note would not redraw its block.
- A press is heard by the article's one click handler (as `data-page-index` is) and never also jumps to the sentence.

**Pointing at other sentences (B3.2 A):** nothing appears. Saved marks can be pressed anywhere in the book; the pointer shows it, and the tooltip says "Bookmark" or "Note".

**One rule for every control** (sign, key B, "Bookmark" in the ⋯ panel, phone's Listen view and sheet):
1. Not saved → it is saved. Reading goes on.
2. Saved → its card opens (§4). There it can be removed.

So a second press **no longer removes** a bookmark (it does today). Reason: it could take a long note with it.

**The message after saving:** "Bookmarked · Add a note · Undo", above the pill, 6 seconds. It stands still while pointed at or focused, like "Back to p. 37", and shows
beside it, or above it where there isn't room (`roomAbovePill` must then hold both heights). One message at a time.

**Keyboard and screen readers**
- The signs are buttons but not Tab stops, like the page numbers: a book has hundreds, and the current one would lose the focus with every sentence. The keyboard's way is **B**; without
  letter keys, "Bookmark" in the ⋯ panel.
- Names: "Bookmark this sentence" · "Bookmark, open" · "Bookmark with a note, open". The panel's button says its state as today.
- Said once, politely: "Bookmarked", "Note saved", "Bookmark deleted", "Bookmark is back". The sign's move from sentence to sentence is never announced.
- List of keys: "B · Bookmark, or its note".

**Phone (B3.3 A):** no sign at the current sentence. The Bookmark button of the Listen view and of the sheet follow the rule above. Holding a sentence: not saved → "Bookmark this sentence", "Play from here"
(as picked on 2026-12-23); saved → "Note…", "Remove bookmark", "Play from here". The words say what happens there, so removing can stay in this menu. The mark at the left gets the two lines when there is a note.
It stays a sign only: 14 dp in a margin of 16 dp is too small to press.

## 4. Notes (B4)

### 4.1 The card
- **Computer:** under the sentence, at the right edge of the text column, 330 px wide; as wide as the text in a narrow window. It never covers its own sentence. No room below → above it. It moves with the text.
- **Phone:** a sheet that stands on the keyboard, with the page and the first words of the sentence. Portrait at 200 % font: the first words go, the field keeps at least two lines, the rest scrolls.
- **With a note** the card opens for reading: the whole note, "Edit", "Remove bookmark". Reading aloud goes on.
- **Without a note**, or after "Edit" or "Add a note": the field, with the cursor in it, "Done" and "Remove bookmark".
- At most one card. Opening another closes (and saves) the first. The card is not modal: the text can still be scrolled.
- From the list ("Note…"): the same card as a dialog in the middle, and the book doesn't move.

### 4.2 Saving, undo
- **What is typed is never lost by closing.** Done, ✕, Esc, a press beside the card, "Library", closing the window, the phone's Back: all save. While typing it is also saved 2 seconds after the last letter.
- When a card that changed something closes: "Note saved · Undo" for 8 seconds; Undo brings the text back that was there when the card opened. That is why Esc can save too.
- An emptied note: the bookmark stays, without a note. "Remove bookmark" removes both: "Bookmark deleted · Undo", 8 seconds, brings back both. Deleting in the list keeps its own line with Undo, as today.
- Enter makes a new line; Ctrl+Enter is "Done". Esc while an input method is composing belongs to the input method.
- Saving fails (disk full): the card stays open with the text and says why; nothing is thrown away. If the card is already gone, the banner of today ("The bookmark was not saved.") plus "Open", which shows the text again.
- Phone: the draft survives a rotation and the end of the process (`rememberSaveable`).

### 4.3 Reading waits (B4.4 A)
- When the field gets the cursor and the book plays (or prepares), it pauses. When the card closes, it plays on, in the middle of the sentence.
- It does **not** go on by itself if the person pressed play or pause meanwhile, moved in the book, or left the reader; on the phone also not if another app took the sound, or the app is in the background.
- The pause is an ordinary one: the sleep timer doesn't count it, and after 5 minutes the step back applies (R10.6).
- Only looking at a note doesn't pause.

### 4.4 One field, not two (B4.3 A)
"Name…" goes; "Note…" replaces it. In the list a bookmark shows its note in bold (first two lines), then the first words of its sentence in one muted line. Without a note: the first words, as today. A short note does what the name did.
The menu of a line: "Note…", "Delete". Pressing a line jumps, as today.

### 4.5 Limits and text
- 1,000 characters (code points, as the core counts). From 900 on a counter shows what is left; pasted text is cut there, and the counter says so. The fields of the page count UTF-16 units: `maxLength` alone would cut emoji too early, so the page counts itself.
- Shown as plain text only: no Markdown, no links. Direction by its first letters (`dir="auto"`).
- 500 bookmarks per book, as today.

### 4.6 Find (search field)
**Yes, notes are found too.** A third group, "In your notes · 2", between chapters and text. It works on what the client already has (at most 500 notes), with the same folding (`utils/fold.ts`, `Folding`), so the core's search and its route don't change. Only the open book. It is the last step and can be left out without harm.

### 4.7 Where notes never go
Not into any log, not on the lock screen or into notifications, not into exports or speech, not to a paired computer. Over the lock screen the Listen view may save a bookmark and undo it; opening a card asks to unlock first (R10.16).

## 5. What is stored

### 5.1 Fields
```rust
pub struct Bookmark {
    pub sentence_id: SentenceId,
    pub created_at: Timestamp,
    #[serde(default, alias = "name", skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// When the note was last changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noted_at: Option<Timestamp>,
}
```
- In `library/<id>/meta.json`, where bookmarks are already. A note therefore moves with its bookmark in the same atomic write through a re-clean, a rename, a removal with Undo, and an update of the app. No second file.
- `MAX_BOOKMARK_NAME_CHARS` becomes `MAX_NOTE_CHARS = 1_000`.
- **`Debug` of `Bookmark` is written by hand** (`has_note`), like `Document`'s; today it would print the name. The same for `BookmarkList` in the API, and `toString` of the phone's `Bookmark` and `BookmarkRow`.
- **Cost:** `meta.json` is written again with every saved place, about once per sentence. Usual (50 short notes): about 10 KB. Worst (500 full notes): 0.5–2 MB. Measure the worst case: saving a place under 20 ms on the desktop, 100 ms on the S10+ **(target)**. If it is slower, limit the notes of one book together instead of adding a file.

### 5.2 Old and new versions
| File from | read by | Result |
|---|---|---|
| released versions (no bookmarks) | new | nothing to do |
| test builds of rounds 12–14 (`name`) | new | the name becomes the note (`alias`), also in their backups and in `waiting-places.json` |
| new | a test build | it doesn't know `note`: bookmarks stay, notes are lost at its next write. Tell the user not to go back to an old test build |
| new | released older version | loses all bookmarks, accepted already (QoL §1) |

The backup stays `"version": 1`, because no version with a backup is released. An object with both `name` and `note` is a mistake (serde refuses it) and costs only itself.

### 5.3 `clean_note(raw, max)` (new, beside `clean_name`)
1. `\r\n`, `\r`, U+2028 and U+2029 become a line break; tabs and blank signs become a space.
2. Control, hidden and direction-changing characters go, by the same table as `clean_name`. **Exception: U+200C and U+200D between two visible characters stay.** Without them Persian words are misspelt and joined emoji fall apart. (Names keep their stricter rule.)
3. Several spaces become one, none at the end of a line, at most one empty line in a row, none at the start and end.
4. Cut at `max` characters, never ending in a space. Nothing left → `None`.
Cleaning twice gives the same as once.

### 5.4 Where a bookmark passes through (all need the new field)
- **Re-clean** (`move_bookmarks`, `one_per_sentence`): two on one sentence become one. Both with a note: the notes are joined, the older first, with an empty line between, cut at the limit. Equal notes are not doubled.
- **Repair of a damaged book** (`salvage.rs`): each bookmark on its own; the note through `clean_note`; a `noted_at` in the future becomes now.
- **Backup** (`BookmarkFields`, `BackupBookmark`, `with_anchors`, `checked`): note and `notedAt` go in and are checked like names today. A note that is too long is cut, not refused.
- **Restore** (`join_into`): bookmarks join as today. Both have a note: the one changed later wins; unknown time or equal → the one that is here. A note never disappears because the other side has none. Restoring twice is the same as once.
- **Books that wait for their PDF** (`join_waiting`, `add_waiting`): the same rule. The room is counted in bookmarks only (20,000) and rests on short names: with notes a backup of them could pass its 10 MB. Add a limit of 500,000 note characters for all waiting books together; past it the bookmark stays and its note is left out and counted. The test that fills the room must include notes.
- **A backup that gets too large:** whole books are left out and named, as today; the open file is still at most 10 MB.
- **Move to a new phone** (`TransferFiles`): the same file and rules, nothing to add. `from_known` takes anchors from the last file and notes from `meta`, so a changed note is in the next one; test it.
- **Texts about the backup** on both apps must say it: "The file shows which books you read, **and your notes**." Also in the README's privacy part.

## 6. Core, API, FFI

| Part | Change |
|---|---|
| `lectrice-domain` | `bookmarks.rs` (field, limit, joining), `names.rs` or a small `notes.rs` (`clean_note`), `backup.rs` |
| `lectrice-app` | `SetBookmark { id, sentence_id, note }`: sets `noted_at` only when the note really changed; logs ids and `has_note`, nothing else |
| `lectrice-infra` | `salvage.rs` |
| `lectrice-api` | `PUT /api/documents/{id}/bookmarks/{sentenceId}` with `{ "note": string \| null }` (the field must be there, as `name` today); answers carry `note` and `notedAt`. The usual body limit (2 MB) is more than enough |
| `lectrice-ffi` (phone) | `BookmarkRecord.note`, `set_bookmark(id, sentence_id, note)` |
| Desktop shell (`src-tauri`) | nothing; it passes the API through and builds backups with the core |

No new error, no new route, no new port. The public core type changes: a line in the CHANGELOG under 0.5.0.

## 7. Page and phone

**Page.** New: `ReaderStrip`, `NoteCard`, `BookmarkMessage` (made from the same parts as `BackButton`: held while pointed at, room above the pill). Changed: `BookmarkMark` (a button with three states), `BlockView` (sign of the
active sentence), `ReadingView` (click handler, narrow margin), `BookmarkList`, `FoundList`, `BookFooter`, `PlayerPopover`, `ReaderScreen`, `ReaderPage`, `DesktopApp` (`openSettings` into the shell, `PhoneMakingLine`), `KeysPanel` text, the mock API. `NameDialog` stays for book names. In `useBookmarks`,
`toggle` splits into `press` (save or open) and `remove`; `rename` becomes `setNote`. Its lane keeps the order of saves, so a slow save can't overwrite a newer one.
A pure `utils/noteDraft.ts` decides when to save, what Undo brings back and what the counter says; a pure rule decides whether reading goes on (§4.3).

**Phone.** `BookmarkKeeper` with the same split and the same case tables; `ReaderSheet.Note`; message in reader and Listen view through `BesideOrStacked`; menu of a held sentence; list rows; the mark with two lines; TalkBack actions "Note" only on saved sentences; `ListeningGuard` for the card; strings of the backup.

Design code by Fable, from an Opus brief that contains the picks and the tables of §1 and §3.

## 8. Edge cases that need a decision in code, collected

- The sentence is saved, the message is still there, and reading has moved on: "Add a note" belongs to **the saved sentence**, not the current one. The view goes there and stays while the card is open.
- B pressed twice quickly: saved, then the card opens. Holding B does nothing more (no key repeat, as today).
- The book has 500 bookmarks: the sign stays empty and today's message shows.
- A backup is restored while a card is open: the draft stays and is saved as the newest note.
- The voice model is changed while a card is open: the reader is built again (`key` with the engine); the card must save first.
- The current sentence is a cue ("Code example."): as today, the bookmark belongs to the cue, the list shows the first words of the code.
- "Read aloud" switches change which sentence is current: the sign follows; saved marks stay.
- Windows' high-contrast mode: outline, filled and lines must still differ **(to check)**.
- Margin notes of the PDF (after this release) want the space beside the text. The sign needs only the first 60 px right of the text; reserve them there.

## 9. Steps

S = a few files, M = a screen part or several layers. Every step ends green, with 200 % letters and both themes looked at.

| Step | What | Size | Needs |
|---|---|---|---|
| **N1** | Core: field, `clean_note`, joining, backup, waiting, repair, route; measure the worst `meta.json` | M | – |
| **N2** | Page: strip, chapter list under it, footer gone, `PhoneMakingLine` | S–M | pick of B1, B2 |
| **N3** | Page: sign with its states, narrow margin; second press still removes, until N4 | S–M | pick of B3 |
| **N4** | Page: card, message, undo, waiting, list; B as in §3; backup texts | M | N1, N3 |
| **N5** | Phone: FFI, keeper, sheet, message, menu, list, texts | M | N1 |
| **N6** | Find in notes, page and phone | S | N4, N5 |
| **N7** | Security look at the changed backup, fixes, black-box test of §10 | S–M | all |

N1 and N2 can run at the same time. N1 should go into the coming release even if the rest waits: **after a release with `name`, the format can't change this easily.**

**Tests**
- Core: `clean_note` table (line-break kinds, 1,000 and 1,001 characters, emoji with U+200D, a Persian word with U+200C, hidden and turning characters, twice = once); alias `name`; joining of two notes; note through re-clean, repair, Undo of a removal, backup → waiting → import; later note wins, both ways, twice; `Debug` never contains the note; the filled waiting room fits into 10 MB; the memory test of the backup.
- API: `note` missing → error; answer holds what was kept, not what was typed.
- Shared case tables (`shared-cases/`, page and phone): `bookmark-press.json` (state × control → what happens), `note-resume.json` (§4.3).
- Page: strip in all three states of `ReaderPage`; no overlap of strip, rail, panel, toast and banner at 320, 480, 720, 900, 1200 and 1440 px and at 300 px height; the width of the text doesn't change when a bookmark is set; two signs in one line; the card never covers its sentence; every way of closing saves; failed save keeps the text.
- Phone: process ended while typing; rotation; locked phone; 200 % font at 360 dp.
- Invented texts only.

## 10. Draft rules for the black-box tester (numbered as in the rules the tester has)

Changed
- **R10.8** A bookmark stands for one sentence, shows its page and its note or its first words, and still points to the same sentence, with its note, after an app update that cleans the book again.
- **R10.11** A backup holds places, bookmarks **with their notes**, names and settings; the rest stays. When a note is different here and in the backup, the one changed later stays.
- **R10.16** add: *A locked phone can save a bookmark and undo that; notes are neither shown nor written before unlocking.*
- **R10.17**, **R10.19** add: *notes too.*

New
- **R10.20** Desktop and web page: in a book, "Library" is always visible at the top left: while scrolling, playing, opening and after an error, with the chapter list open or closed, at every window width and text size. One press leads to the library; the book opens again at the same place. It never covers text.
- **R10.21** Desktop: a gear at the top right of a book opens Settings; the book plays on. The library has Settings in the same corner. The ⋯ panel has neither "Open another PDF…" nor "Settings…".
- **R10.22** Desktop and web page: a bookmark sign stands beside the sentence being read and moves with it, also in lists, headings and at 200 % letters. One press fills it and saves the sentence. The words of the text never move because of it. Pointing at other sentences shows nothing.
- **R10.23** Pressing the sign of a saved sentence (or B, or the Bookmark button, on both devices) opens its card and deletes nothing.
- **R10.24** A note has up to 1,000 characters and keeps its line breaks. However the card is closed, the text is saved. A change, and a removed bookmark with its note, can be undone for 8 seconds.
- **R10.25** Reading pauses while a note is written and goes on afterwards if it was playing before. Looking at a note doesn't pause it.
- **R10.26** Find also finds words in the notes of the open book.
- **R9.2** also holds for notes: no word of a note in any log. They are not spoken and not in exports.

Tools: `library/<id>/meta.json` before and after; a note with a word that occurs nowhere else, to look for in the logs; hand-edited backups (note of 5,000 characters, with hidden characters, both fields); the raised cleaner version build of R10.8.

## 11. If another option is picked

| Pick | What changes here |
|---|---|
| B1.1 B | only the word; the label for screen readers stays |
| B1.2 B | needs the strip anyway wherever the free margin is narrower than the button, so two layouts to build and test |
| B1.2 C | rules for showing it (mouse, focus, touch, pause); R10.20 loses "always" |
| B2.1 B | gear needs its own place in three layouts: under the chapter list, above the pill, beside the toasts in windows over 1440 px |
| B2.2 B | §2 falls away; "Open another PDF…" should then be called "Library" too |
| B3.1 B, C | §3 position; C moves the text with every sentence |
| B3.2 B | a sign for the sentence under the pointer; none for keyboard and touch; the F8 C decision for the computer is changed |
| B3.3 B | right margin of 52 dp on every page of the phone |
| B4.1 B | the card opens in step 1 of the rule; the message goes |
| B4.1 C | the controls stay switches; removing a bookmark with a note must then ask or be undoable everywhere |
| B4.2 B, C | notes as part of the text layout; B only in wide windows and against the PDF's margin notes |
| B4.3 B | `name` stays and `note` is added; both are cleaned, limited, joined and searched |
| B4.4 B | the card must hold on to its sentence while the page scrolls away |

## 12. Risks, and questions for the user

| Risk | What we do |
|---|---|
| The strip takes 48 px from every window | the text already stands in the middle of the window; low windows get a lower strip |
| Text column in narrow windows is 28 px narrower | once and for good, no jumping; saved marks leave the text |
| People used to B as an on-off switch | the message has Undo; the list of keys says it; only testers know the old way |
| Notes make private data in the backup file more private | the texts beside the buttons say so; file rights stay 0600 on the desktop |
| Large `meta.json` with many long notes | measured in N1 |
| More work before the release | N1–N3 fulfil most of the wishes; N6 can wait |

**Only the user can answer**
1. The picks ("all recommended" is enough).
2. Should all of this be in the coming release, or may the phone's part (N5) and finding in notes (N6) come one release later?
