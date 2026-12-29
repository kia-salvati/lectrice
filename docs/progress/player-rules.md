# The rules of the player (package W2a, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §1.2, §1.4–§1.7, §1.9. It builds on `player-above-the-pages.md`. Almost nothing here is drawn; the small player, "Listen to …" and the messages come after it.

## When a sentence can't be heard
`utils/audioErrors.ts` decides, `hooks/usePlayback.ts` does it, `shared-cases/audio-errors.json` holds page and phone to it.
- Once more, then left out; the third in a row stops. "In a row" ends when a sentence was heard to its end, or the reader pressed Play or went somewhere else.
- Leaving a sentence out is the same step as reaching its end, so the sleep timer and the end of the book work there, too.
- While nobody listens, a sentence that fails is nobody's business: Play asks for it again.
- A sentence that isn't in the book any more: the book is read again. If its text is another one now, the reading goes on at the place the server moved. If it still isn't there, it is left out: no endless round. The same for a voice that isn't in the model.
- The sound of a clip that can't be played fails twice, with an event and with the refused `play()`. Whoever comes first drops the clip, so it counts once.
- Only on the page: a server that doesn't answer stops at once.
- "Skip sentence" is gone. "Try again" is Play.

## The sleep timer goes from book to book
`hooks/sleepClock.ts` holds the choice and the time heard. There is one, in `playerStore`; each playback reads it when it begins. The rule for another book is in `sleep-timer.json` (`books`).

## Keys
`hooks/useShortcuts.ts` (was `useReaderShortcuts`). Space belongs to `HeardBook`, so it works on every screen where a player is seen; elsewhere it scrolls. A dialog lets it through with `letsPlay` (the settings only). In a book that is only shown the other reading keys do nothing, and B says so.
As before in the reader, a button that was only clicked doesn't keep Space; one that was reached with Tab does.

## For the screens
| What | Where |
|---|---|
| What the small player shows on this screen, or null | `useSmallPlayer({ isLibrary, isInSettings })` → state, words, buttons, `leadsTo` (whole name, for screen readers), `stateText` (announce when it changes) |
| Its actions | `togglePlay`, `startAgain`, `playback.moveTo({ kind: 'step', by })`; the moon: `sleepPart(playback.sleep.choice, playback.sleep.minutesLeft)` |
| "… waits at p. 265 · Go back to it" | `usePlayer((p) => p.waiting)`, `goBackToWaiting()`, `dismissWaiting()`. It follows a new name and goes when the book is removed or heard again |
| What the player has to say | `usePlayer((p) => p.message)`, `playerMessageText(kind)`, `dismissMessage(id)`. `HeardBook` has it read out already |
| "garden.pdf was added · Open" | `imports.added`, `addedNewsText`, `imports.dismissAdded(id)`; without `documentId` there is no "Open". Read out already |
| Why the voice stopped | `playback.failure`, `voiceFailureText`; the banner is in `ReaderScreen` |
| Short names | `shortTitle(title)`; `documentTitle` first, for a book without one |

## Every case of §1.2 that is the page's
Before: held after `player-above-the-pages.md`. New: made here. The test files are in `frontend/tests/`; without a name it is `player.test.ts`.

| Case | | Shown by |
|---|---|---|
| Library, chapters, find, other screens | before | "the voice goes on in the library", "a thousand moves" |
| Settings | voice before, Space new | "Space is left to a field…" |
| Questions | before | the same: Space rests; media keys: "the voice goes on in the library" |
| Another book opened to look | before | "a look at another book" |
| A PDF added, one or many | new: opens nothing | `importQueue.test.ts`: "while a book is read nothing opens by itself" |
| A PDF from the file manager | new rule: shown at once, the voice goes on | the same file: "is shown at once" |
| Another voice, another model, a switch that fails | before | "another voice model", "a switch that fails" |
| Speed, "read aloud", what the page looks like | before | "a thousand moves", `playback.test.ts` |
| A voice sample | before; new: Play ends the sample | "one voice at a time", `voiceSample.test.ts` |
| A note, in either book | before | "a note in either book", `note-resume.json` |
| A backup restored | new: both books are named | `backup.test.ts`: "names the heard and the shown book" |
| An export starts, runs, ends, fails | new: one that finds no engine no longer stops the voice | "an export that finds no voice" |
| The heard book renamed | before | "another name shows in the player" |
| Its PDF added again | before | "a text that was made again: the sentence goes on" |
| Its text replaced | before; new: the old place isn't saved over the moved one, and a shown book gets its new text, too | the same, "shows also in a book that is only on the screen" |
| The heard book removed, another one removed | before; new: timer off | "a removed book stops for good", "the sleep timer survives…" |
| Sleep timer, end of the book | before; new: another book, "Start again" | "the sleep timer goes on", "a finished book begins again" |
| The page's process dies | before | "after a reload" |
| No loudspeaker, a sentence that can't be made | new | `audioErrors.test.ts`, `playback.test.ts` |
| Media display: book, chapter, "Lectrice" | before; new: the file's name for a book without a title | "the media display" |

## Tried in Chrome with the mock
Space in library, book, shown book, search field and under a dialog; B, C, S, F and Ctrl F in a shown book; a sentence that fails, left out while the voice goes on; the banner, "The voice stopped" in the library, back to the book and "Try again".
Not tried: the real window with WebKitGTK, Windows, a real voice that fails.
