# 04 · Reader

Status: **decided**.

## 1. Goal

Show the cleaned book as large, calm text filling the screen (design D, Quiet style), mark the sentence being read,
keep it in view while listening, and let the user jump anywhere with one tap. Page markers show where each part sits in
the original PDF but are never spoken.

## 2. User flow

1. The reader opens from the Library (file 02), after an import (file 03) or from the small player (file 25 §3.5), scrolled so
   the **saved sentence** sits at **35 %** of the screen height, highlighted. Paused unless opened to be listened to
   (the Continue card's play button and the others of file 25 §3.1). While another book is listened to, this one is **only shown** (§3.9).
2. Play (pill, file 05) → the highlight moves sentence by sentence; the text follows (follow-scroll).
3. The user scrolls by hand → follow-scroll stops; a **"Back to current"** chip appears (↓ if the highlight is below the
   view, ↑ if above). Tap it → smooth scroll back, follow-scroll resumes, the chip hides.
4. **Tap a sentence** → the highlight and the playback position move there. Play/pause stays as it was. Follow-scroll
   resumes. **Hold a sentence** → a small menu: bookmark, note, "Play from here" (§3.5).
5. While playing, scrolling down (or 4 s untouched) shrinks the pill to a round button; scrolling up brings it back
   (file 05).
6. Back (gesture or ◁) → where the user was before: the Library, or Settings or an export page if the book was opened from there. The
   voice reads on, and the small player is there.

## 3. Rules & logic

### 3.1 Layout

- Edge-to-edge; a **status scrim** (the screen's `bg` at 94 % alpha, status-bar height) over text that scrolls under the
  status bar. No top bar.
- Text column: left/right margin 16 dp, lines at most 640 dp long, in the middle of a wider screen (a phone on its side, a
  tablet). Narrow: 28 and 520 dp, Wide: 8 and 800 dp (§3.8). A finger beside the text scrolls it, too.
- Top padding = status inset + 24; bottom padding = what stands at the bottom (the pill, or "Listen to …" above the small
  player) + 48, so the last line can scroll above it.
- `LazyColumn`, **one item per block**, `key = block.id`, `contentType = block.kind`.

### 3.2 Block rendering (first brief §8.4, Quiet)

| Kind | Look | Spoken |
|---|---|---|
| `heading` level 1 | Noto Serif 26/34 600, margin 48 top / 16 bottom | yes |
| `heading` level 2 | 22/30 600, 32 / 12 | yes |
| `heading` level 3 (and deeper) | 19/28 700, 24 / 8 | yes |
| `paragraph`, `note` | Noto Serif 19/32 400 (text size L), paragraph spacing 16 | yes |
| `listItem` | a bullet paragraph (indent 16, "•") | yes |
| `code` | Roboto Mono 14/20 on `bg2`, radius 8, padding 12, **scrolls sideways inside the block** with the 24 dp right-edge fade while more is hidden (README §4.4); under it the cue line "Read as “Code example.”" (Roboto 13/18 `fg2`) when "Read code & tables aloud" is off | cue only (or its sentences when on) |
| `table` | its text as shown, monospace like code (keeps columns), cue line "Read as “Table.”" | cue only (or its sentences when on) |
| `caption` | Roboto 14/20 italic `fg2` | silent (or its sentences when on) |

- A paragraph is **one `Text` with an `AnnotatedString`**: each sentence is a range; the current sentence gets the `hl`
  background and `hlFg` text (radius 4 via a custom span drawer, padding 0 2), cross-fading 120 ms.
- **Only the block holding the current sentence recomposes** when the highlight moves (its index comes from a
  `derivedStateOf`; other blocks read stable data).
- If the reader benchmark shows jank (spec §12), that one paragraph composable switches to `Canvas` + `TextMeasurer` with
  layouts cached per block. Not before.

### 3.3 Page chips

- Placement: a chip **"p. {label}"** (`label` = the printed page label, `pages` lookup, else the PDF page number) is drawn
  **inline at the sentence where the page changes** (the first sentence whose `pageIndex` differs from the previous
  sentence's), and at the first block of the book. Port of `planPageMarkers` from `frontend/src/utils/pages.ts`.
- Drawn with `InlineTextContent` (Roboto 12/16 `fg2`, 1 dp `line` border, radius 6, height 20, padding 0 6, margin-right 6).
  Not selectable, **never spoken**, not part of any sentence range. A tap on it shows that page as the PDF has it; the page
  viewer covers the screen, and the voice reads on.
- TalkBack: "Page 265" (and "PDF page 279" when the label differs from the PDF page number).
- Inside code/table blocks no chips are drawn; a page change inside such a block shows its chip on the next spoken block.

### 3.4 Follow-scroll

- State `followScroll: Boolean` (`rememberSaveable`), true on open, after a tap-to-jump, a chapter/section jump, "Back to
  current", closing the Listen view, when the user comes to the heard book from the small player or the Library, and when a
  book that was only shown becomes the heard one.
- **The first scroll** has no animation. It goes to the sentence of the player, or in a book that is only shown to the place
  where it was left. Nobody who has scrolled before the text and the player are ready is taken back.
- Whoever has scrolled away stays there: also after a visit to another screen, and when another book takes over.
- While true: when the current sentence changes, scroll (animated, spring) so the **top of the sentence's line** sits at
  **35 % of the viewport height**, only if it is outside the band 20 %–60 % (so short steps inside the band don't move the
  page; fewer motions while reading along).
- The highlight must never hide behind the pill or the chip (the 60 % band edge is above them on every phone size; at
  200 % font the band is 15 %–50 %).
- A **user drag or fling** of the list sets it false, and so does looking at a place that was found (file 07 §3.4). Other
  programmatic scrolls don't.
- Chip direction: compare the current sentence's block index with the visible range; ↓ if after the last visible item,
  ↑ if before the first. When hand-scrolling brings the current sentence back inside the 20–60 % band, the chip hides and
  **follow-scroll turns back on**, so the user doesn't have to find the chip.
- Chip: right 16, 12 above the pill (or the collapsed button), height 40 (48 touch), `bg2`, 1 dp `line`, icon + "Back to
  current" `label`. TalkBack "Back to current sentence".

### 3.5 Tap to jump

- A tap (README §4.1) on text → `TextLayoutResult.getOffsetForPosition(tap)` → the sentence whose range contains that
  offset. A tap in the gap between sentences picks the nearest one before it.
- Tap on a **heading** → its sentence. Tap on a **code/table** block → the block's cue (read code off) or the first of its
  sentences (on). Tap on a **caption** with read code off → the next playable sentence after it (core's start rule).
- Effect: `playback.jumpTo(sentenceId)`; play/pause kept; follow-scroll on; the position is saved (file 13).
- **In a book that is only shown** the same tap means "listen from here": §3.9.
- **Holding a sentence** (500 ms) opens a menu there: "Bookmark this sentence", or "Note…" and "Remove bookmark"; and
  **"Play from here"**, which jumps and plays. No double-tap, so taps fire immediately (no 300 ms wait).
- TalkBack: each sentence isn't a separate node (too many). The paragraph is one node; it has the actions of that menu for each
  of its sentences ("Play from “…”"); TalkBack's own reading of the text is unaffected.

### 3.6 Without a voice

- The reader works fully: text, chips, chapters, tap-to-jump (it moves the highlight and saves the position).
- The pill shows "Voice not installed" / "Tap to download" (`accent`); tapping the status opens S2 instead of the Listen
  view (file 05).

### 3.7 Volume keys

While the reader (or the Listen view) is on screen, the volume keys change the **media** volume
(`setVolumeControlStream(STREAM_MUSIC)`).

### 3.8 The look of the page

⋯ → **"The page"** (a sheet that doesn't darken the text above it) and Settings → Reading have the same controls. A press
shows at once, in the open book too.

| Control | Values (first = usual) |
|---|---|
| Three ready pages | "Usual", "Airy", "Clear letters": one press for letters, lines, spacing and width; size, paper and quiet stay. None is marked when single things were changed |
| "Text size", A− and A+ | 15 · 17 · **19** · 22 · 26 · 32 · 38 sp for paragraphs, shown in percent; headings grow along; times the system font scale |
| "Paper" | System · Light · Cream · Dark · Black · Strong contrast · Strong contrast dark; for the whole app |
| "Change one thing" | Letters: Usual · Clear · Dyslexic. Lines: 1.68 · 1.95 · 2.2. Spacing between letters / words: 0 / 0 · 0.03 / 0.1 · 0.06 / 0.2 of the letter size. Width: 16 dp and 640 dp · 28 and 520 · 8 and 800 |
| "Quiet the other paragraphs" | off · on: the paragraph that is read keeps its colour, the others are paler; pictures stay. Only in the heard book |
| "Keep the screen on" | off · on |

- **The line stays:** after any change the current sentence stands at the same height, if the text follows the voice; else the
  line that stood in the reading band.
- **In no frame** does the text stand elsewhere first: it is put in its place after it is laid out and before it is drawn. The same
  when a book is opened, when the phone is turned, and with other letters of Android.
- **Two fingers** on the text set the size. While they move, only the picture of the page grows or shrinks; when they leave, the
  text is laid out once at the nearest of the seven sizes, and "Text 116 %" shows for a moment. The line between the fingers
  stays where it is, from the first frame on. No tap, hold or scroll comes out of it.
- **While two fingers are down the page doesn't follow the voice,** also when the next sentence begins. Afterwards it follows again,
  with the next sentence that begins.
- **Keep the screen on** works only while all of this is true: the switch is on, this book is heard and plays, the text follows
  or the Listen view is open, the app is in front, and the phone isn't locked. A pause, a call, the sleep timer, scrolling away
  or leaving the reader end it at once.

### 3.9 A book that is only shown

While another book is listened to (file 25 §3.1), or when the heard book is no longer this one, the reader has nothing that
belongs to the voice:

- **No** highlight, no follow-scroll, no "Back to current", no "Back to p. …", no banner, no pill, no player sheet, no Listen
  view; no paragraph is paler. The text stands where the book was left.
- **At the bottom:** the small player with the heard book, if that was played. 12 dp above it, or in the pill's place without
  it: **"Listen to {title}"** (`accent`, 48 dp high) and a round button **"Chapters and find"**. Where they don't fit side by
  side they stand above each other.
- **"Listen to {title}"** starts at the book's own place, not at the text on the screen. Until the book is ready the button
  shows a spinner and the other book reads on.
- **A sentence that is tapped,** and "Play from here", listen from there. If that sentence isn't read aloud, from the next one
  that is. "Back to p. …" leads to the place where the book was left, if that is more than five sentences away.
- **Chapters, bookmarks and places that were found** only move the view. The round button opens the chapters, or the words of the
  last search. Bookmarks and notes work as ever.
- "The page" can't be opened here (it hangs on ⋯); two fingers and Settings do it.

**When it changes:**

| From | To | What happens |
|---|---|---|
| just opened, nobody listens | heard | the pill is there from the start: loading, then at its place. "Listen to …" never flashes by |
| only shown | heard | the text goes to the voice's sentence and follows; the pill comes in the place of the small player. TalkBack stands on its play button |
| heard | only shown | the text stays where it is; the player sheet with the export page, speed and sleep sheets, "Listen with" and the Listen view close. Chapters, "The page", an open note and the viewers stay |

While a book is still on its way (nobody listens to another one) only its play button can be pressed: Play means "listen as soon
as it is there", a second press takes that back.

## 4. States

| State | What shows |
|---|---|
| Loading (`get_document`) | `bg` with a centred 16 dp spinner after 150 ms; the pill shows disabled but for Play; in a book that is only shown, no button yet |
| Re-cleaning | "Updating this book's text…" + indeterminate bar (file 03 §3.4) |
| Error | `DocumentNotFound` → back to the Library with "That book isn’t in the library any more."; `DocumentDamaged` → back to the Library, which says how to repair it; other errors → centred "Something went wrong." + "Try again", which opens the book again: its text is read anew and the player is asked as at every opening, so no voice starts by it, also not when the book was opened to be listened to. Android's Back leaves |
| Empty document | can't happen (import refuses `PdfNoText`) |
| Offline | no difference |
| Slow phone | "Preparing audio…" / "Catching up…" in the pill (file 12); the reader itself is unaffected |
| 200 % font | R12: text 38/64 sp, pill status one line with ellipsis, pill 72 dp |

## 5. Edge cases

- **Highlight inside a code block** (read code on): the current code sentence is highlighted inside the block; the block
  scrolls sideways so the highlight's start is visible.
- **Very long paragraph** (several screens): follow-scroll targets the sentence's line, not the block top
  (`LazyListState.scrollToItem(index, offset)` with the offset from the text layout).
- **Rotation:** the current sentence keeps its 35 % position after the re-layout; follow-scroll state survives
  (`rememberSaveable`).
- **Tapping while the list is still flinging** stops the fling (normal Compose behaviour) and is **not** a jump.
- **Highlighted sentence with no visible text** (empty after cleaning): skipped by the core's playback order; never current.
- **Larger letters in Android:** the window is built anew; the reader, an open note and the place stay.
- **Process death in the reader:** the navigator restores `Reader(docId)`; the document reloads; position from `meta.json`. If
  another book was the heard one, this one is only shown again (file 25 §3.7).
- **Another book is listened to when this one opens:** it reads on; this one is only shown (§3.9).
- **The text is made anew while the book is open:** file 03 §3.4.

## 6. Where it lives

| Piece | Module |
|---|---|
| `ReaderScreen`, `ReaderText` (LazyColumn), `ParagraphText`, `CodeBlock`, `PageChip`, `BackToCurrentChip` | `feature:reader` / `core:designsystem` |
| `ReaderViewModel` (document UI model, current sentence from `PlaybackController.state`, follow-scroll is **view state**) | `feature:reader` |
| Heard, only shown or not known yet: `Stand` · two fingers: `PinchSize` · the line that stays: `LineKeeper` · `KeepScreenOn` | `feature:reader` |
| The look of the page: `PageLook`, `ReadyPage`, `TextSize` · its controls: `PageLookControls` | `core:model` · `core:designsystem` |
| Pure helpers: `planPageMarkers`, `printedLabel`, sentence ranges, `blockIndexOf(sentenceId)` | `core:model` (ported from `frontend/src/utils/pages.ts`, `sentences.ts`) |
| Core | `get_document` (existing) |

## 7. Data and persistence

- View state (`rememberSaveable`): `followScroll`, scroll position, Listen view open, sheet open.
- The document UI model is held by the ViewModel for the reader's life (not persisted).
- Position: file 13.

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Design D on the phone, Quiet style, no top bar | user | 2026-10-06 / 2026-10-23 |
| "Back to current" chip instead of the spec's "locate" pill button | approved design | 2026-10-23 |
| Highlight at 35 %, move only when outside 20–60 % | Opus (35 % from the design; the band is new) | 2026-10-24 |
| Scrolling the highlight back into view turns follow-scroll on again | Opus | 2026-10-24 |
| No text selection / copy in v1 (conflicts with tap-to-jump) | Opus | 2026-10-24 |
| Text size stops 15/17/19/22/26 sp, and since 2026-12-25 also 32 and 38 | Opus (the mockup shows 5 stops, L default) | 2026-10-24 |
| The look of the page: ready pages, papers, letters, two fingers, "Keep the screen on" | user (design option A) | 2026-12-25 |
| A book that is only shown: "Listen to {title}" and a round button; the values of §3.9 | user (design option A) + Opus | 2026-12-25 / 26 |

## 9. Done when

- [ ] Opening a book puts the saved sentence at 35 %, highlighted.
- [ ] While playing, the highlight never sits behind the pill or chip, at 412 and 360 dp, at 100 % and 200 % font.
- [ ] A hand scroll shows the chip with the right arrow; tapping it returns; scrolling back by hand also restores follow.
- [ ] Tap-to-jump works on paragraphs, headings, code (both switch states) and captions as in §3.5.
- [ ] Page chips appear exactly where `planPageMarkers` says (a JVM test on an invented document) and are never in the
      playback order.
- [ ] Code blocks scroll sideways with the fade only while cut; no scrollbar anywhere.
- [ ] Macrobenchmark on the generated 400-page book: < 1 % janky frames while scrolling (spec §13).
- [ ] TalkBack: page chips read "Page 265", paragraphs offer "Play from here".
- [ ] A book opened while another one is read has no highlight and stands where it was left; "Listen to …", a tapped sentence and
      "Play from here" take over, chapters and bookmarks don't.
- [ ] Two fingers and every choice of §3.8 leave the line in its place, and no frame shows it elsewhere.
- [ ] The screen stays on only under the conditions of §3.8.

## 10. Design screens

R1, R2, R3, R9, R11, R12, `page-light`/`page-black` (no scrollbars). The look of the page and a book that is only shown:
`design/2026-12-25-next-version-options.html`.
