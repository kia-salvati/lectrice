# Eleven faults between the parts, and the rules that came of them (page 0.6.0)

An independent reader looked for faults after all parts of the page were joined. Each one was shown by a failing test first. The notes of the parts say how things work; this one says what was missing between them.

| Fault | Cause | Rule now | Shown by (`frontend/tests/`) |
|---|---|---|---|
| The page crashed when the open book got a shorter text | `openText` wrote on sections that were gone | sections that aren't there are left out | `shorterText` |
| A note at a sentence that was gone couldn't be seen, and the book waited for it | the card was drawn only beside its sentence | the note goes along with its sentence (`utils/movedSentence.ts`); a card without a place stands in the middle of the window. The bookmarks are read again with the text | `shorterText` |
| A book began to speak into a note | a new playback didn't know what the reading waits for | `player/holds.ts` counts who holds the reading and why; every start says what it waits for (`start.waitsFor`) | `comingBook` |
| A book on its way took over although Play was pressed at another one | only the store's own `togglePlay` gave it up | the playback tells a press on Play (`onPlayPressed`) from a going on (`begin`, `goOn`) | `comingBook` |
| Two lists of voices stopped the book for good | each list thought that it owned the one element | `player/samples.ts` holds the one running sample and whose it is | `twoSampleLists` |
| No player after a look at another book or "Go back to it" | `wasPlayed` was forgotten with the book | `playedBooks`: all that were played since the start; a removed one is forgotten | `player` |
| The same PDF again drew the whole text anew | the same words in new objects | `readAnew` in `playerStore`: what says the same stays the same object | `sameText` |
| Messages ran out unseen | viewers and the chapters sheet weren't counted | see "What hides a message" | `coveredMessages` |
| A PDF from the file manager wasn't shown when others were added, too | the wish belonged to the whole run of the queue | it belongs to the file | `importQueue` |
| A finished book came back as "Paused" | only its place was kept | `isFinished` goes along | `player` |
| ▶ did nothing when the list of voices could not be read | nothing asked for it again | Play does, and says so if that fails, too | `player` |

Two old ones: a place behind the last sentence that is read (a source list, or a footnote after its switch was turned off) led to the first sentence of the book, now to the last one that is read, and a press there does nothing.
And a book that was removed while it was brought back after a reload is not in the player again.

## Who waits for what
- A press on Play is never made to wait, not even over an open note: `listenTo`, "Go back to it", "Start again", the pill, a media key, "Try again".
- What comes without a press waits for a note: a book that arrives (`hearComing`). The book counts as played and is in use.
- A text that is made again goes on as it was: reading, or waiting for the same thing, also for a sample.
- A sample is ended by any book that begins.
- Play before it is known whether there is a voice is "Preparing audio…" at once, so a look at another book doesn't take it back.

## A book on its way
It is given up by whoever wants to hear another one (all presses above, and a sentence pressed in a book that is only shown). It comes all the same after a pause of the book before, a step or a jump in it, a note, a sample, a look at another book.

## The same text, another object
Everything that is drawn or counted from the text alone depends on `document.blocks`, not on `document` (`BookText`): the document is another object with every new name, place or takeover. For 28,000 sentences the comparison takes 10 to 27 ms (measured in Node, not in WebKit).
A text that is really another one is still drawn in one piece; that happens only when a damaged book is repaired while it is open.

## What hides a message
`hooks/openDialogs.ts` knows a third kind, `sheet`: the chapters stand where the messages above the pill would be, and hide nothing else. `useIsCovered` is for cards in the corner, `useIsPillCovered` for what stands above the pill; `useOffer` takes it as an argument. A new window over the page has to count itself.

## Files from outside
One file: shown as soon as it is in, whatever else is in the queue. Two, one after the other: the last one. Several at once: only told. The page can't tell a selection from single files if the system starts the program once for each, as Windows does: then the last one is shown. Whoever gathers them must be the shell.

## The random walk
`playerRandomWalk.test.ts` does random things with three books, two lists of voices, an open note and a voice that gets lost, beside a small model of the rules above. A few walks run with every test; `SEEDS=600 node --test tests/playerRandomWalk.test.ts` runs many, `FROM=812 SEEDS=1` one of them again.
