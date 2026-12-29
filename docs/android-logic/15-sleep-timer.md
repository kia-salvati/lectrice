# 15 · Sleep timer

Status: **decided**.

## 1. Goal

Let the user fall asleep listening: playback stops by itself after a chosen time or at the end of the chapter, gently,
at a sentence boundary, without losing the place.

## 2. User flow

1. Player sheet → **Sleep timer** / "Off" ⌄ → chips **Off · 15 min · 30 min · 45 min · 1 h · End of chapter** (R6). Or the
   Listen view's **Sleep** button → a small sheet with the same chips.
2. Pick one → the row reads "Stops at 23:41" (or "End of chapter"); the pill shows ☾ + "28 min"; the Listen
   view's Sleep button turns `accent` with "28 min". On other screens the small player shows ☾.
3. When the time is up, the current sentence finishes, the volume fades out and playback pauses.
4. Pick "Off" to cancel.

## 3. Rules & logic

- **The timer belongs to the player,** not to a book or a screen. It goes on while the user is on other screens or looks at another
  book (file 25). It is set in the heard book's reader.
- **Counting:** the timer counts down **only while there is sound** (a paused book, a call, a note, a voice sample and "Preparing audio…"
  don't count). The short quiet between two sentences (file 16 §3.6) belongs to the reading and counts. "Stops at HH:MM" = now +
  remaining, always with 24 hours.
- **The end:** the sentence in which the time runs out, or in the quiet after it, is the last one: it is heard to its end, then the book
  pauses. The volume fades from 100 % to 0 over the last 3 s **of its words** (or the whole sentence if shorter), so the fade ends with
  the last word and not in the quiet after it; it is restored after pausing.
- **End of chapter:** pause **before the first sentence of the next chapter-level entry** (file 07 §3.2: the current
  chapter's end), or at the end of the book. Before the first entry it means the end of the first chapter. Disabled (chip
  `aria-disabled`, `line` text) when the book has no TOC.
  - If the user jumps to another chapter, "End of chapter" follows the **new** current chapter.
- **Another book takes over, or becomes the heard one while nobody listens:** the timer goes on. Minutes stay as they are; "End of
  chapter" means the chapter of the new book. **If that book has no chapters, the timer goes off,** and a message says so: "The sleep
  timer is off: this book has no chapters." (file 25 §3.6). The same happens when a book gets a new text without chapters.
- **The heard book is removed:** the timer goes off, unless another book is just about to take over.
- **Pill / Listen view text:** remaining minutes, rounded **up** ("28 min", "1 min"); for End of chapter the pill shows ☾ only
  (no minutes) and the Listen view caption reads "Chapter".
- **After it fires:** the timer resets to **Off**; the place is the sentence after the last one, and is saved (file 13); read-ahead
  stops **at once** (the read-ahead governor's rule 2, file 08 §3.3: the user is going to sleep, so no 60 s wait). **A book that is
  about to take over doesn't come any more:** without the timer it would read all night.
  A snackbar on the next app open is not needed (the user was asleep).
- **Shake to extend:** not in v1.
- **Media buttons while the timer runs:** pause/play keep the timer (counting pauses with playback).
- The same rules hold on the computer; the cases stand in `shared-cases/sleep-timer.json`.
- Not persisted: a process death resets it to Off.

## 4. States

| State | Shown |
|---|---|
| Off | row "Off"; no moon |
| Timed | "Stops at 23:41"; pill "☾ 28 min" |
| End of chapter | "End of chapter"; pill "☾" |
| Disabled chip | End of chapter without a TOC |
| Another screen, or a book that is only shown | ☾ in the small player, from 400 dp of screen width on; the time isn't shown there |

## 5. Edge cases

- Book ends before the timer: Finished. Minutes that are left stand still and go on with the next Play.
- The last sentence before the end can't be read: it is left out, and the timer stops there all the same.
- A book that plays from its audiobook file: the phone doesn't know where the file's pauses begin, so there the fade ends with the quiet
  after the last word.
- The same minutes picked again start anew, also in the last sentence.
- Timer of 15 min set while paused: starts counting at play.
- Screen off: the timer runs with the player (not in the UI), so it works with the screen off.
- Speed change: the timer is in wall-clock playing time, unaffected.

## 6. Where it lives

`SleepWatch` in `core:playback`, part of the player, with a look every second while there is sound; its rules, `SleepRules`, and its
state, `PlaybackState.sleep` (`Off | Minutes(totalMinutes, remainingMs) | EndOfChapter`), in `core:model`. UI: `SleepChips` and the
rows in `feature:reader`. No core change.

## 7. Data and persistence

None (in memory with the player).

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Sleep timer in v1 with Off / 15 / 30 / 45 / 1 h / End of chapter | approved design (first brief Q4 drawn in R6) | 2026-10-23 |
| Counts only while playing; finishes the sentence; 3 s fade | Opus | 2026-10-24 |
| Not persisted; resets after firing | Opus | 2026-10-24 |
| The fade ends with the last word, not in the pause after it | Opus (spec of 2026-12-25 §3.3) | 2026-12-25 |
| ~~Changing book cancels it~~ → it goes on with the next book; "End of chapter" goes off in a book without chapters, with a message | Opus (spec of 2026-12-25 §1.4) | 2026-12-25 |

## 9. Done when

- [ ] 15 min fires after 15 min of playing (a debug speed-up hook for tests), at a sentence end, with the fade. With Long pauses the last
      word is still the quietest: nothing of the fade is left for the quiet after it.
- [ ] Pausing 5 min in the middle moves "Stops at" by 5 min.
- [ ] End of chapter stops before the next chapter's first sentence; disabled without a TOC.
- [ ] Works with the screen off.
- [ ] Another book takes over: the minutes go on; it fires while a book is on its way: silence.
- [ ] Every case of `shared-cases/sleep-timer.json` passes.

## 10. Design screens

R6, R13 (Sleep button), R1 (pill moon).
