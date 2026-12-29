# A place found only shows itself; a double-click selects (package W3, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §1.3, §1.8, §4.1 no. 3, 4, 5, 17. It goes on from `player-rules.md` and `long-text.md`.

## Find
- **A place in the text is only shown:** the voice, the saved place and the way back stay as they are. Following stops, so the round sign in the pill leads back. A press on a sentence listens from there. Chapters and bookmarks with a note that stand in the results still move the voice, as in their own lists.
- **Steps** (`hooks/useFoundSteps.ts`): Enter, Shift + Enter, two arrows, or a press on a line. The first one is the first place from the upper edge of the text in view on, so a place that can be seen already counts. Round at the ends. A step may be asked for before the answer is there; a new letter withdraws it.
- **Pages of places** (`hooks/useBookSearch.ts`): the server gives 100 at a time. The first place is found by halving, the last one by asking for its page alone. The list holds one run of pages and begins anew when a step leads far away; "Show earlier ones" stands above it then.
- The core stops counting at 10,000: "9,999+", and the 9,999th is the last one that is stepped to. In a book with more, what comes after it is not reached.
- **At most ten places a second** are shown with Enter held down: the presses in between are added up, so the page has time for the next sentence.
- **The words stay** when the list closes. "Chapters" and C put them away (`putAway`), Ctrl + F brings them back with their place (`bringBack`), without another search. ✕, Esc and an emptied field forget them.
- **The mark** of the place is a second highlight, `found-here`. A highlight can't have the frame of the picture, only colours.
- **In a window under 1,200 px** the sheet would cover the place, so its list folds: the upper edge stays, the text shows below it (`roomOfSheet`). "Show the list", ↓ or a new letter unfold it. Meanwhile the page has as much more room above the text (`utils/roomAbove.ts`, as for the panel "Aa"), so that a place in the first lines of a book isn't left behind the sheet.

## Presses on the text (`pages/ReaderPage/useTextPress.ts`)
- One press waits 250 ms for a second one. Until then it is only a look (`marked` of `ReadingView`): nothing is read, saved or scrolled.
- **Near the voice** (the same or the next section) the whole text looks at once as it will afterwards, so nothing is drawn when the voice moves. **Far away** only the pressed sentence changes: drawing everything in between takes WebKit up to half a second, too much for somebody who only selects a word.
- A key, the wheel, a bookmark sign, a page number, any other button, or leaving the book comes after the press, so it counts at once. Another sentence takes its place.
- Systems allow more than 250 ms between two clicks. Such a second press takes the move back; the sentence before begins anew. In a book that was only shown, the other book is heard again, but the new place of this one stays.
- Page numbers and bookmark signs never wait.

## Tried
- Chrome with the mock: presses, code boxes, find in wide and narrow windows, 720 × 540 also with letters of 200 %, light and dark, a book that is only shown.
- Chrome with the real core, 1,000 pages, 4,524 places: 15 to 60 ms for a step, also across the whole book, 60 to 220 ms for the first one.
- WebKitGTK 2.54 in a window of its own with real mouse and key events, painted without a graphics card: double-clicks 60 to 230 ms apart move nothing, 290 ms apart is taken back.
- **The voice while somebody steps,** same window, load of 15 to 19, longest wait between two clips: nothing done 0.67 s, scrolling three times a second 1.22 s, Enter three times a second 1.10 s; Enter held down up to 1.56 s in one run and 0.88 s in another. A step costs what a scroll costs. Not measured on a quiet computer.

Not tried: the real desktop window, WebKitGTK 2.50 (AppImage), Windows, a screen reader.
