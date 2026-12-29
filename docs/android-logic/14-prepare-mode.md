# 14 · Prepare mode (conditional)

Status: **built**, and shown only where it helps (§3, "When it is offered"). It was conditional: built **only if** the M1 spike put a
phone the user cares about in the **amber or red** RTF band (user 2026-10-23: "prepare while charging" only if needed; spike plan
§6).

| Spike result (sustained RTF) | What is built |
|---|---|
| green ≤ 0.6 on the phones that matter | nothing from this file |
| amber 0.6–0.9 | Prepare, offered from the slow-phone tip at speeds > 1.2× (spike plan §6) |
| red > 0.9 | Prepare, offered first: also on S4 after the model download and in the player sheet |

## 1. Goal

On a phone that can't make speech as fast as the user listens, make the audio **ahead of time, while charging**, into the
normal audio cache, so later listening plays straight from it with no "Catching up…".

## 2. User flow

1. **From the slow-phone tip (R7p):** "Prepare this chapter while charging" → the chapter from the current sentence to its end
   is queued; a snackbar "Lectrice prepares this chapter while the phone charges. ⋯ shows how far it is."
2. **Slow phones only:** S4 adds a line "This phone makes speech slower than real time. Prepare books while charging
   for smooth listening." and the player sheet gets a row "Prepare while charging" / "Off" ⌄ with chips
   **This chapter · Next 3 chapters · As much as fits** (the cache cap limits it), and "Cancel" once something was asked for.
3. Plug in the charger: the job runs (notification "Getting ready…"). Unplug: it pauses.
4. Listen later: prepared sentences play at once.

## 3. Rules & logic

- **When it is offered:** in the player sheet of the **heard book**, on a phone whose voice model is too slow for 1×, while a
  computer makes the audio (file 24 §3.13), or when something was asked for already. Not for a book that plays from its audiobook
  file. The sheet belongs to the heard book, so a book that is only shown (file 25) can't be prepared from its page: its "current
  sentence" would be another book's.
- **One range for each book.** It stays with its book: when another book takes over, or the book is only shown, the range goes on.
  Removing the book ends it.
- **Job (core C21):** `StartPrepare { document_id, voice_id, engine_id, read_skipped, from_sentence, to_sentence }`. The
  sentences in playback order in `[from, to)` are synthesized at **priority 3** (same as exports; FIFO with those of the same
  model) and written to the **audio cache** (encoded like read-ahead clips), not to a file. Already-cached ones are skipped.
- **Ranges:** "This chapter" = current sentence → the current chapter's end (file 07 §3.2). "Next 3 chapters" = to the end of
  the third chapter-level entry after the current one. "As much as fits" = to the book's end, stopping when the cache
  reaches **cap − 100 MB** (≈ 5.6 h of 1× WAV). It counts the clips as they lie in the cache, 17 characters a second: with their whole
  commas and without the pauses (file 16 §3.6), whatever is set.
- **Pinning:** while a prepare range exists for a document + voice + engine, `retain_around` keeps that range
  (core C21 adds `pinned: Option<Range<SentenceId>>` to `AudioRetention::retain_around`), so the 60-minute window doesn't
  delete what was just prepared. The pin is lifted when listening passes the range's end, when the user turns Prepare off,
  or after 14 days.
- **Running:** the app's work service, only while the phone is **charging and the battery isn't low** (or the computer makes it);
  foreground type `mediaProcessing` (API 35+) / `dataSync`. Stops (pauses) when unplugged. **What the computer refuses of a range** (a
  very long sentence) the phone makes in the end, with the charger: file 24 §3.13.
- **Engine:** a chapter is prepared only with the listener's own model, the one that is in use (Settings): of what another one makes he
  would hear nothing. While exports with another model are to be made, it says "Waits until the audiobook is made" and goes on after them.
  Exports that wait for the end of listening (file 10 §3.6) don't hold it up, as the listener's model is loaded then. While listening, it
  yields (priority 3).
- **Progress:** sentences done / total of the range; the sheet row shows "Preparing · 40 %" or **new** "Ready up to Ch. 9".

## 4. States

| State | Shown |
|---|---|
| Waiting for the charger, also for what the computer has left of a range | row "Waits for the charger" (**new**) |
| Running | "Preparing · 40 %" + notification |
| Ready | "Ready up to Ch. 9" |
| No voice installed, or it can't be loaded | "Waits for the voice"; no work runs. Goes on by itself when the voice is there |
| Exports with another model are to be made first | "Waits until the audiobook is made". Goes on by itself after them; the wait counts as no start |
| Nothing new after 30 starts in a row (cache or phone full, damaged book) | "Stopped. Lectrice tries again later."; tried again when the app is opened, the charger or the computer comes, or the voice changes |

## 5. Edge cases

- Voice or speed change: speed doesn't matter (1× clips); a **voice** change makes the prepared clips useless for listening
  (other voice).
- **Other pauses** don't matter either: they aren't in the clips (file 16 §3.6). **A word that is switched meanwhile** (file 16 §3.7): the
  range goes on with the words it was started with; the few sentences that are read differently now are made when the listener comes near
  them.
- **A sentence that can't be read** is left out and counts as ready, as nothing more can be prepared for it. Three in a row end the work,
  with what is there.
- **Another book takes over while the computer makes a range:** the computer drops what it has of the old book, the range, too. It is
  sent again after up to 30 seconds. On the phone alone nothing is interrupted.
- A jump outside the prepared range: normal read-ahead applies there.
- **Android clears the cache** (its "Clear cache" button or low storage; the audio cache is in `cacheDir`, file 20 §3.2):
  prepared clips may go too. `prepare_status` then reports fewer sentences ready (it counts after the C29 refresh), and they are
  made again at the next charge. Accepted: prepared audio is still a cache; putting it in `filesDir`
  would hide it from Android's "Cache" and from the system's low-storage cleanup.
- Prepare and export of the same book with the same voice + engine: the export reuses the prepared clips.

## 6. Where it lives

`core:work` (`PrepareCenter`, `BackgroundWorkService`), `feature:reader` (`PreparePresenter`: row, ranges; tip button), core **C21**
(job + pinning), ffi `start_prepare`, `cancel_prepare`, `prepare_status(docId)`.

## 7. Data and persistence

The clips are ordinary cache files. The pin and the range live in the core (a small `prepare/<docId>.json` record so a
restart keeps them). DataStore: nothing new.

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Only if the spike says so | user | 2026-10-23 |
| Into the cache, not a file; the window grows for that book | spec §8.5 | 2026-10-23 |
| Ranges, pinning, the 14-day pin limit, red-phone S4 line | Opus | 2026-10-24 |

## 9. Done when (only if built)

- [ ] On the slow phone at 1.5×, a prepared chapter plays with no "Catching up…".
- [ ] Unplugging pauses the job; plugging in resumes it.
- [ ] Prepared clips survive the 60-minute window while pinned.

## 10. Design screens

R7p (the button); the red-phone S4 line and the sheet row are not drawn yet (Fable draws them only if this is built).
