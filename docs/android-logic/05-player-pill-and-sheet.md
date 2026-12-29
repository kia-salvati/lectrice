# 05 · Player pill and player sheet

Status: **decided**.

## 1. Goal

Control listening without leaving the text: a floating **pill** at the bottom of the reader (previous · play/pause · next ·
status · ⋯) that shrinks to a single round play button while you read, takes a few well-separated gestures, and grows into
the **player sheet** (speed, voice, sleep, chapters, export, library) or, by tapping its status, into the **Listen view**
(file 06).

The pill and the sheet belong to the **heard book** and are only in its own reader. On every other screen, also in the reader of
another book, stands the small player: file 25 §3.5.

## 2. User flow

1. In the reader, the expanded pill sits at the bottom. Tap ⏯ to play/pause, ⏮ ⏭ for the previous/next sentence.
2. Tap the **status** ("Ch. 7 · p. 265 ⤢") → the Listen view opens (container transform from the pill).
3. Tap **⋯** (or drag the pill up) → the player sheet opens at its half height; drag it to full or down to close.
4. **Long-press ⏯** → the speed scrubber pops up; slide to a speed, release to apply.
5. **Swipe the pill sideways** → next (finger moves left) / previous (finger moves right) sentence.
6. While playing, scrolling the text down (or 4 s without touching) **collapses** the pill to a round play button with a
   thin progress line; scrolling up or swiping up on the button expands it again.
7. In the player sheet: section jumps, a book slider, **Chapters, Find, Bookmark, See page**, speed, voice, sleep timer, "The
   page", what is read aloud, "Export audiobook" (pushes the export page, file 10) and "Library".
8. The first time the pill shows while playing, a one-time hint explains the gestures (R1h).

## 3. Rules & logic

### 3.1 Expanded pill geometry (Quiet)

- Absolute, left 12, right 12, bottom 12 + gesture inset; height **56**; radius full; `bg2`; 1 dp `line`; padding 0 8.
- Items left to right: ⏮ icon button 48 ("Previous sentence") · ⏯ 48 touch / 40 visible `accent` circle with `onAccent`
  icon ("Play"/"Pause") · ⏭ 48 ("Next sentence") · **status** (flex 1, min width 0, height 48, radius 12, one line,
  trailing `open_in_full` 16 `fg2`) · ⋯ 48 (`more_horiz`, "Player and settings").
- The pill is under the sheet's scrim when a sheet is open (the sheet's own transport row takes over).
- The small player has the same place and height, so nothing jumps when one follows the other.

### 3.2 Status text (one line)

Parts are joined with " · "; **fixed parts never shrink**; only a chapter name without a number gets an ellipsis.

| Situation | Text | Tap does | TalkBack label |
|---|---|---|---|
| Normal (playing or paused) | `Ch. 7 · p. 265` | Listen view | "Chapter 7, page 265. Open the Listen view" |
| …with speed ≠ 1× and screen ≥ 400 dp | `Ch. 7 · p. 265 · 1.5×` | Listen view | "… at 1.5 times speed …" |
| …with the sleep timer on | append `· ☾ 28 min` (moon icon 16 + minutes left) | Listen view | "… sleep timer 28 minutes …" |
| Chapter without a number | `Preface · p. xi` (the title, ellipsis) | Listen view | "Preface, page xi …" |
| No TOC | `p. 12 of 18` | Listen view | "Page 12 of 18 …" |
| Before the first TOC entry | `p. iii` | Listen view | "Page iii …" |
| Preparing (waiting for the first audio) | spinner 16 + `Preparing audio…` | Listen view | "Preparing audio" |
| Catching up (audio ran out mid-play) | spinner 16 + `Catching up…` | Listen view | "Catching up" |
| Finished | `Finished · play to start over` | Listen view | "Finished. Play to start over" |
| No model | `Voice not installed` (`accent`) | **S2 Choose model** | "Voice not installed. Tap to download" |
| The voice has stopped: no voice can be loaded, three sentences in a row failed, or the sound output doesn't work | `The voice stopped` | **shows the banner** with the reason (again, if it was closed; file 12 §3.1) | "The voice stopped. Tap for details" |
| The audiobook file is gone (file 23 §3.7) | `File missing` | **shows its banner** | "File missing" |

- Width rules: below 400 dp the speed part is dropped (it stays in the sheet and the Listen view); if the sleep part still
  doesn't fit, only the moon icon stays. The `open_in_full` icon is dropped below 400 dp.
- **Below 360 dp** the status shrinks to just its `open_in_full` icon button (48), so the Listen view stays reachable
  (spec said "hide"; changed, README Changes #6).
- Live region: announces only when the chapter or page changes, or the state changes (preparing, catching up, finished).

### 3.3 Pill states and the collapsed button

```mermaid
stateDiagram-v2
  [*] --> Expanded
  Expanded --> Collapsed: playing AND no sheet AND (scroll down ≥ 24 dp OR 4 s no touch)
  Collapsed --> Expanded: scroll up ≥ 24 dp OR swipe up on the button OR playback paused/stopped
  Expanded --> Hidden: a sheet or the Listen view is open
  Hidden --> Expanded: it closes
```

- **Collapsed:** a 56 dp round button (`bg2` + 1 dp `line`, `accent` play/pause icon) at right 16, bottom 12 + gesture
  inset, plus a **2 dp progress line** (`accent` on `line`, book percent) across the bottom just above the gesture handle.
  Tap = play/pause (its only job). Long-press = speed scrubber. Swipe up = expand. TalkBack: "Pause" / "Play", custom
  action "Show the player".
- The morph between the two (R1t) is a 320 ms spring of position and size; instant under reduced motion.
- Pausing always expands the pill (paused = the user is probably about to do something).

### 3.4 Gestures on the pill (thresholds: README §4.1)

| Gesture | Target | Result |
|---|---|---|
| Tap ⏮ / ⏯ / ⏭ | expanded | previous sentence / play-pause / next sentence |
| Tap status | expanded | per §3.2 |
| Tap ⋯ | expanded | player sheet at half height |
| Drag up (start anywhere on the pill except during a long-press) | expanded | the sheet follows the finger from the pill's top edge; release → nearest detent, a fling goes one detent further; released below 30 % of the half height → closes |
| Horizontal swipe ≥ 48 dp | expanded (anywhere) | next (left) / previous (right) sentence; the status text nudges 120 ms in the swipe direction |
| Long-press ⏯ 500 ms | expanded or collapsed | speed scrubber (§3.5) |
| Swipe up | collapsed | expand |

**Previous and next are strict:** ⏮ always goes to the previous sentence in playback order (it never "restarts the current
one"); ⏭ to the next. At the first sentence ⏮ restarts it; at the last, ⏭ does nothing (a short haptic `REJECT`).
The same rule holds on the lock screen and headset (file 09).

### 3.5 Speed scrubber

- Pops 8 dp above the ⏯ button: a vertical stack of 6 chips, **2× at the top … 0.75× at the bottom**, the current one
  selected (`accentContainer`). The finger stays down from the long-press.
- Sliding over a chip highlights it (haptic `SEGMENT_TICK` on each change). **Releasing** on a chip applies it. Releasing
  away from every chip applies the last highlighted chip; if none was highlighted, nothing changes.
- Back or a tap outside closes it without a change. TalkBack users use the sheet's Speed control instead (custom action
  "Change speed" on the pill opens the sheet scrolled to Speed).
- Speed applies at once (file 16).

### 3.6 The player sheet (R4, Quiet single page)

- Modal bottom sheet: `bg2`, top radius 28, handle 32 × 4 in a 48 dp handle area, scrim behind. **Half detent** =
  `min(600 dp, 70 % of the screen height)`; **full** = top at status inset + 16. Opens at half. Drag follows the finger
  (`AnchoredDraggable`), detents as in README §4.1.
- Content, top to bottom:
  1. **Transport row**: ≪ section 48 ("Previous section") · ⏮ 48 · ⏯ 64 touch / 56 visible · ⏭ 48 · ≫ section 48 ("Next
     section"). Section rules: file 07 §3.5. Long-press ⏯ → speed scrubber here too.
  2. **Book slider** (16 below): track 4 dp `line`, active `accent` (book percent), **buffered** part `accentContainer` from
     the thumb to `readyAheadMs` ahead (core C25; absent if 0), thumb 20 dp. **Chapter ticks** 2 × 8 dp `fg2` at the start of
     every chapter-like entry (file 07 `isChapterNode`), only if there are ≤ 60 of them. Under it: "Ch. 7 · 49 %" left,
     "4 h 12 min left" right (`caption` `fg2`): from the start of the sentence that is read, with the pauses, at the speed that is set
     (README §4.7).
     - Dragging the thumb shows a bubble above it: "p. {label} · Ch. {n}" for the target. Release → jump to the first
       playable sentence with id ≥ `round(fraction × (sentenceCount − 1))`; play/pause kept; follow-scroll on.
     - TalkBack: a slider "Book position, 49 percent"; volume-style steps of 1 % jump to that place.
  3. **Chapter line** (16 below): line 1 `label` 16 500 "7. Long Documents › 7.3 Tables of
     contents that tell the truth" (2 lines max), line 2 `body-s` `fg2` "38 % of this chapter · 9 min left in it · Page 265 · PDF
     page 279 of 589".
     No TOC: line 1 "Page 12 of 18 · PDF page 12".
  4. **Four tools** under it: **Chapters** (the outline) · **Find** (the same sheet, opened in its field) · **Bookmark** (the
     current sentence) · **See page** (the page of the PDF).
  5. **Speed:** − and + in steps of 0.05, and the six known speeds one tap away (file 16 §3.3).
  6. Rows (48–56, divider 1 dp `line`), first how it sounds, then the book:
     - `record_voice_over` **Voice** / "Heart · US · female" ⌄ → expands inline: 6 rows (the current voice first, then the
       5 other voices of its group) + text button "All 28 voices" (expands to all, grouped). Each row has a 48 `volume_up`
       sample button. File 16.
     - `headphones` **Audio** (only with a linked audiobook, file 23) · `computer` **Computer helper** (file 24).
     - `bedtime` **Sleep timer** / "Off", "Stops at 23:41" or "End of chapter" ⌄ → inline chips. File 15.
     - **The page** / "Text size, paper, letters" › → file 04 §3.8.
     - **Read aloud** / "Footnotes off · code and tables off" ⌄ → two switches, for all books, as in Settings.
     - **Prepare while charging** (file 14).
     - `download` **Export audiobook** / "Pick the voice, quality and speed" › → pushes the export page (file 10).
     - `menu_book` **Library** › → closes the sheet and goes to the Library (playback continues).
- **Pushed page** (export): slides in from the right (320 ms), the sheet goes to full; its back arrow or system back pops it.
- Back closes the pushed page first, then the sheet. Closing returns focus to ⋯.
- When another book takes over, the sheet closes with everything that belongs to the voice (file 04 §3.9).

### 3.7 One-time hint (R1h)

- Shown **once ever**: the first time the expanded pill has been visible for 3 s while playing.
- An `inverseBg` tooltip above the pill: "Tap here for the Listen view. Drag up for more. Long-press play for speed." +
  "Got it". It also counts as seen when the user uses any of those three gestures first.
- Never shown to TalkBack users (they get the custom actions); DataStore `hint.pill = true`.

### 3.8 Playback state (what the pill renders)

`PlaybackState` (from `PlaybackController.state`) is about the heard book, whatever the screen shows: `documentId`, `title`,
`currentSentenceId`, `pageLabel`, `status`, `speed`, `voiceId`, `readAloud`, `source` (file 23), `sleep` (file 15),
`readyAheadMs`, `error` and `voiceStop` (why the voice stopped), `isInterrupted` (a call has the sound), `isWaiting` (for a note
or a sample), `wasPlayed`, `onItsWay` (the next book). The reader shows it only while its book is the heard one.

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> VoiceMissing: no bundle installed
  Idle --> Paused: book opened, or brought back after a restart
  Idle --> Finished: the same, when its saved place is its last sentence
  Idle --> Preparing: "Listen to …", play on the card
  Paused --> Preparing: play
  Preparing --> Playing: first audio ready
  Playing --> Paused: pause / stop key / audio focus loss / headphones unplugged / sleep timer
  Playing --> CatchingUp: player buffering mid-play (not right after play or a jump)
  CatchingUp --> Playing: audio ready
  Playing --> Finished: last sentence ended
  Finished --> Preparing: play (from the first sentence)
  Preparing --> VoiceFailed: engine can't load
  Playing --> VoiceFailed: three sentences in a row failed / no sound output
  Playing --> Preparing: jump / another voice model loads / another book takes over
  VoiceFailed --> Preparing: Play or Try again
  VoiceMissing --> Preparing: Play, once a model is installed
```

`Preparing` covers the engine load on the first play (up to 3–8 s on slow phones) plus the first sentence.

## 4. States

| State | Pill | Sheet |
|---|---|---|
| Loading or updating the book, or it is on its way into the player | disabled (40 % `line` icons, no actions), but Play is kept for this book: the button looks like "Preparing", the book plays once it is there, and a second press takes that back. Leaving the reader while its text still loads drops it, too; once the text is there the book comes and plays | can't open |
| Preparing | spinner status; the ⏯ circle becomes `accentContainer` with an `onAccentContainer` pause icon and a 2 dp `accent` ring spinning (R3) | same in its transport |
| The voice has stopped | "The voice stopped" / "File missing" | everything can be pressed; Play tries again |
| No model | "Voice not installed" | transport disabled; speed/voice/sleep still editable; export row disabled with "Needs the voice" |
| Another book is heard | no pill: file 04 §3.9 | closed |
| Offline | no difference | no difference |
| Slow phone | "Catching up…"; the slow-phone tip (file 12) | — |
| 200 % font | pill 72 dp, status one line with ellipsis (R12) | rows grow; the sheet scrolls inside |

## 5. Edge cases

- **Tap vs swipe vs drag on the status area:** decided by movement and time (README §4.1); a gesture that moved > 8 dp is
  never a tap, so a sideways swipe on the status never opens the Listen view.
- **Long-press then drag up:** once the scrubber is open, vertical motion moves through the chips, never the sheet.
- **Collapsed while a snackbar shows:** the snackbar sits 12 above the collapsed button.
- **The sheet open when playback finishes:** status rows update; the sheet stays.
- **Voice changed in the sheet while paused:** only the next play uses it; nothing synthesizes until then.
- **Other pauses in Settings, or a word switched there** (file 16 §3.6, §3.7): counts from the next sentence on, playing or paused; the one
  that was begun is heard to its end as it was. The next Play then doesn't step back. A book that plays from its audiobook file stays as it
  is. While a computer helps, it is the same.
- **A sentence that was heard before such a change, or before another voice, and is started again** (a tap on it, the first sentence with ⏮)
  comes with what is chosen now, and is heard to its end.
- **A book that was read to its end** is Finished when it comes back, and Play, also on a headset, begins it again. From the Library and
  after a restart the saved place decides: the last sentence that is read means read to the end. With "Go back" the player knows it. A
  book that was paused in its last sentence and is still in the player reads that sentence to its end.
- **A stop key** (headset, car) is a pause: the pill and the small player say "Paused", the sleep timer stands still, Play goes on at the same
  sentence (file 09 §3.4).
- **A book in which nothing is read aloud** (only footnotes, for example) can't be played; the button does nothing.
- **Rotation with the sheet open:** stays open at the same detent (`rememberSaveable`).
- **Export page open, export finishes:** the page changes from E2 to E4 in place.
- **No TOC:** section buttons are disabled (`line` icons, `aria-disabled`, TalkBack "Previous section, unavailable").

## 6. Where it lives

| Piece | Module |
|---|---|
| `PillPlayer` (expanded/collapsed/morph), `SpeedScrubber`, `HintTooltip`, `SheetScaffold`, `SegmentedControl`, `BookSlider` | `core:designsystem` |
| `PlayerSheet` (content), `ReaderViewModel` actions (`play`, `pause`, `next`, `previous`, `jumpTo`, `setSpeed`, `setVoice`, `setReadSkipped`, `nextSection`, `previousSection`) | `feature:reader` |
| `PlaybackController` interface | `core:model`; implemented by `Media3PlaybackController` in `core:playback` |
| Pure helpers: `playerStatusParts` (port of `frontend/src/utils/playerStatus.ts`), `timeLeft`, `tocLocation`, `chapterLabel` | `core:model` |
| Core | `playback_order`, `speak_sentence` (via the DataSource, file 09); **new** C25 `ready_ahead_ms` |

## 7. Data and persistence

- DataStore: `hint.pill`; speed, voice and what is read aloud are for all books (file 16).
- View state (`rememberSaveable`): sheet open + detent, pushed page, voice list expanded, sleep row expanded, pill
  collapsed.

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Quiet pill: collapse while reading, drag-up sheet, long-press speed, swipe ± sentence | user (approved v2) | 2026-10-23 |
| Status tap opens the Listen view; ⋯ stays the player sheet; chapters two taps away (README §4.2) | design + Opus (best practice) | 2026-10-23 / 24 |
| The chapter line gets a visible `toc` icon + "Chapters" label (the mockup's line has no icon) | Opus, part of the chapters decision | 2026-10-24 |
| Below 360 dp the status becomes an icon button instead of hiding | Opus | 2026-10-24 |
| ~~The chapter line is the button for the chapters~~ → four tools under it: Chapters, Find, Bookmark, See page | user (design option A) | 2026-12-23 |
| The pill only in the heard book's reader, the small player elsewhere | user (design option A) | 2026-12-25 |
| Strict previous/next sentence everywhere (no "restart current") | Opus | 2026-10-24 |
| Pausing expands the pill | Opus | 2026-10-24 |
| Slider is draggable (seek in the book) with a page/chapter bubble | Opus | 2026-10-24 |
| Export row says "Pick the voice, quality and speed" (the mockup's "…, format and…" dropped with MP3) | user (M4B only) | 2026-10-23 |

## 9. Done when

- [ ] Every row of §3.4 works on both test phones; a swipe or drag never also fires a tap (instrumented gesture tests).
- [ ] The status text matches §3.2 for each situation at 412, 360 and 340 dp widths.
- [ ] Collapse/expand follows §3.3 and never happens while paused.
- [ ] Scrubber: release on 1.5× sets 1.5× (status shows it at ≥ 400 dp); release outside after hovering 1.25× sets 1.25×.
- [ ] The sheet's half detent shows the transport, slider, chapter line and the four tools without scrolling on a 412 × 915
      phone.
- [ ] Slider drag shows the bubble and jumps on release.
- [ ] R1h shows once and never again (also after a restart).
- [ ] TalkBack can do everything without gestures (custom actions + buttons).

## 10. Design screens

R1, R1c, R1t, R1h, R1s, R3, R4, R5, R6, R12.
