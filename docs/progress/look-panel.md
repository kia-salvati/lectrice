# "Aa": the panel for the look of the page, and quiet paragraphs (package W5b, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §2.1, §2.5, §9. The values, papers and letters behind it are W5a's (`utils/pageLook.ts`, `hooks/pageLook.ts`).

## What is where

| Part | File in `frontend/src/` |
|---|---|
| All the choices, once, for the panel and for Settings → Reading | `components/PageLook/PageLook.tsx`, with `ReadyPageChoice` and `PaperChoice` |
| The panel in the reader, and what it covers | `components/PageLook/LookPanel.tsx` |
| "Aa" in the strip, Esc, the focus | `pages/ReaderPage/ReaderLook.tsx`; open or not: `useLookPanel.ts` |
| Quiet paragraphs | `writeTextLook` in `hooks/appearance.ts`, `[data-quiet]` in the stylesheets of the text |

"Aa" stands left of the gear, also on the web page, which has no gear, and in a book that is only shown. It gets its place in the strip like "Chapters" does, when the book is open.

## The panel and the text
- **Beside the text** where there is room: the text moves to the left, at most to the window's edge. It never gets narrower for it, so its lines stay the same and nothing is laid out anew.
- **Over the text** otherwise (the rail is open, a narrow window, large letters). Then the panel says how far down it reaches (`roomOfLookPanel`), and the sentence that is read goes right below it (`clearView.ts`), with its start at the top, so it grows downwards when letters
  do. The panel gives way: it leaves 5 rem free, in a low window a third of the room, and scrolls. That is a fixed number: reckoned from the letters the panel would move with each choice, and the line with it.
- **At the start of a book** the page can't scroll further up, so the text gets as much room above it as the panel is high, while the panel stands over it (`setRoomAbove`). Nothing in view moves by that.
- At 720 × 540 with letters of 200 % two lines of the text are seen whole, and of the panel the ready pages; the rest of it is scrolled to.
- When a choice makes the text so wide that the panel comes to stand over the line, the line goes below it. Else it stays at its height.
- **A press on the text closes the panel and does nothing else,** as beside an open note: the text moves back at that moment, and the press would land on another sentence. The pill works meanwhile. Esc closes it, too, and gives the focus back to "Aa". The ⋯ panel and the chapters sheet close it.

## The fonts
They are fetched when the choices are shown (`prepareLetters`), and put into the page when the voice has room for it (`player/voiceRoom.ts`). A choice is marked at once; if the letters take longer than about half a second, "Letters on their way…" stands beside "Change one thing" until they are there. It is
only seen, not announced, and moves nothing. The sample on "Clear letters" has the usual letters until then.

## Keyboard and screen reader
Ready pages, papers and the four single settings are groups of radio buttons: arrow keys choose, and the arrows don't move the voice. A screen reader says a radio button itself when it is chosen ("Letters, Clear"), so nothing else is announced: that would be twice. The
size is changed by plain buttons and is announced ("Text size: 116 %"). The chosen ones have a ring or an edge, and the paper's name stands beside "Paper".

## Quiet paragraphs
- One colour for all paragraphs but the one that is read, also for those that were read already: they are paler without quiet, too, and two greys would say nothing here. Footnotes, captions and the line above code take it as well. Page numbers, bookmark signs, links, the marks of a search,
  the note card and pictures keep their own.
- The paragraph that is read has one colour, too. Without quiet its sentences turn paler one by one; with it the page changes from paragraph to paragraph only.
- With quiet off nothing is different from before.
- `[data-quiet]` stands on the sections and only in the book in the player, playing or not. When a shown book is listened to, or gives way, its sections are written again, from the view outwards (`heardChanged`).
- The paragraph is marked with `data-read-now`.

## A trap: a variable on the text
The first version said the width of the text in a variable on the `article`, to move it aside. All of the text inherits it: "Aa" cost 0.45 to 0.53 s in one piece in a book of 1,000 pages, and "Airy" up to 1.1 s (WebKitGTK 2.54.3). It is written out twice now: about 0.1 s, and 0.12 to 0.18 s for "Airy".
So `long-text.md` holds for every element around the sections, not only for the page's root.

## Fixed on the way
Closing the chapters sheet with Esc in a book that is only shown moved the text by half a window: its button in the strip got the focus back, and Chrome scrolls to where a sticky element began. Focus that goes back into the strip needs `preventScroll`.

## Decided here
- "Change one thing" is open from the start when the page is none of the ready ones: whoever changed something finds it again.
- Under "Quiet the other paragraphs" stands "In the book you listen to": in another one the switch seems to do nothing.
- The text size is in percent everywhere, also in the ⋯ panel, where it stays, and for Ctrl + and −.
- The rows "Text size" and "Theme" of the settings are gone. The line of text there stands below the choices, in a frame.
- The samples of the ready pages say "Calm words in a row" in two fixed lines; in the picture the last word was cut.

## Measured and tried
- **Chrome with the mock,** web and desktop, 1400 × 900, 1100 × 760, 900 × 600, 720 × 540, and 200 % letters: each choice, the height of the line, the keys, the focus, what is announced, the other panels. All seven papers.
- **What changes with quiet on,** in a book with every kind of block: over 30 steps at most two blocks got another colour with the paragraph, and only the paragraph itself with a sentence. No block changed its height.
- **A bare WebKitGTK window, a book of 1,000 pages** (6,684 blocks), longest piece of work in ms, two turns:

| | 2.50.4 | 2.54.3 |
|---|---|---|
| next paragraph, quiet off (middle of 12) | 29, 0 | 69, 92 |
| next paragraph, quiet on | 40, 27 | 101, 101 |
| quiet switched on | 28, 43 | 70, 76 |
| "Aa" opened | 111, 35 | 89, 103 |
| "Airy" with the panel open | 157, 110 | 176, 165 |
| "Usual" after it | 64, 55 | 599, 147 |

All of that book is quiet after 0.7 s (2.50.4) and 0.7 to 3 s (2.54.3, by load). The line that is read stayed at its height, to half a pixel. The laptop had other work (load 12 to 20 on 16 threads). The fonts were in the page from the start here.

With the fonts fetched by the panel (load 8): "Aa" opened for the first time takes 0.6 to 0.7 s on 2.50.4 and 0.4 to 0.8 s on 2.54.3 in one piece, as long as nobody listens, because the fonts are put in at once then; opened again at most 0.05 s.

**Silence when it is changed just before a sentence ends,** 2.54.3, load 17 to 20, five times each, in seconds: nothing done 0.2 to 0.5; quiet switched 1.0 to 1.7; paper 0.5 to 2.1; "Airy" and "Usual" 0.4 to 2.7. The pieces of work are short (at most 0.16 s for quiet), but they follow each
other, and changing the clip needs several turns between them. On 2.50.4 at a load of 12: 0.12 and 0.19, once each. It is the loop of `long-text.md`; from paragraph to paragraph nothing of this happens.

Not tried: the real window of the app, Windows, a real screen reader, a phone's browser.
