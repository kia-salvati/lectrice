# The library: a list that plays, "Find a book", PDFs from everywhere (package W4, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §1.8 (the library), §1.9 (drop), §4.1 no. 2, 6, 7, 8, 10, 11. Contract: `docs/2026-12-25-core-0.6-contract.md` §2, §3. It goes on from `files-voice-audiobook.md`.

## Time left: one place (`utils/timeLeft.ts`)
- The core's numbers for pauses and characters per second stand there and nowhere else; `tests/timeLeft.test.ts` holds them to `pauses.json` and `time-left.json`.
- `secondsToHear(length, { pauses, rate })` is used by the list, the ⋯ panel, the chapter line and both audiobook panels. A `SpokenLength` is the core's shape: characters and three counts of pauses. `PlaybackOrder.lengthFrom[i]` has it from each sentence on.
- **For the pauses setting:** `usePauses()` in `hooks/settings.ts` always says `natural`. Make it the stored setting, and every time on every screen follows. Until the page sends `pauses` with its requests the sound itself is still the short one.
- The words of a line: `utils/bookProgress.ts`. Over an hour in steps of five minutes, only in the list; the panel keeps the exact minute.

## ▶ at a book (`player/startBook.ts`)
The player needs the book's text, the library doesn't.
- The text is fetched and handed to the player; it is never drawn there. The press shows at once: "Opening…", or "Updating this book…" for one that is cleaned again. **The book before is read on until the next one is there,** then the usual "… waits" comes.
- `coming` in `playerStore` is the one book that is on its way. A press on another book gives the first one up, on the server too. A second press on the same one takes it back, as the pause button does during "Preparing audio…"; the second click of a double-click is ignored. Whatever else is listened to meanwhile (`listenTo`, Play, "Go back to it") wins, too. A look at a book changes nothing.
- It fails: the reason stands in the line of the book, until something is listened to or the library is left.
- A finished book begins with its first sentence.
- `cannotSpeak(engine)`: no voice, and Play can't bring one. Then ▶ leads to the voices (desktop) or to the book with its banner (web).

## The list
- `LibraryBookRow` takes what the player knows of the heard book as words and numbers, so a new sentence draws nothing unless one of them is another. Its functions come in one object that stays the same; keep it that way.
- After another book took over, the line of the one before is read again, once its place has arrived (`useLeftBook`, `savedPlaces`).
- `reading: null` (a book of an older version): asked for when its line is seen for the first time, one book after the other, each once (`uncountedBooks`). Until then the line says when the book was opened.
- "Find a book" is a list of its own beside the whole one (`useBookPages` serves both), so clearing the field shows the old list at once and names of books are known while it is searched.

## PDFs
- `DropLayer` stands once in `App` and once in `DesktopApp` and takes files on every screen, above an open dialog, too.
- `usePdfChooser` is the file window: the library's button, the setup screen, and Ctrl + O.
- `AddOptions.opens`: `atOnce` for a file from the file manager; `whenQuiet` for Ctrl + O: it opens on every screen unless a book is read; nothing for a drop: only the library opens it. Nobody is taken away from a question, a note or the settings: then it is told.
- The desktop page keeps the web view's own find field closed (Ctrl + F, Ctrl + G, F3) on every screen.

## Measured (Chrome, built page, core 0.6 as a debug build, a book of 1,000 pages with 28,000 sentences)
- ▶ at it while another one is read: the line answers at once, the text is there after 0.35 to 0.5 s, and no frame took longer than 67 ms. From the press to the voice 0.5 s, 4.8 s where the first sentence had to be made.
- 300 books, 300 lines on the page, 20 quick steps: no task over 50 ms; only the heard line is drawn, when its button changes. 150 of them not counted: 10 questions after a walk to the end, one at a time.

Not tried: the real window with WebKitGTK (a file dragged in from outside, above all), Windows, a screen reader.
