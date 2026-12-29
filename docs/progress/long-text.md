# A very long book doesn't silence the voice (page 0.6.0)

A sentence that is over needs the page's thread for a moment: the next clip is put in there. A book of 1,000 pages (6,684 blocks, 28,155 sentences) kept that thread busy for up to four seconds in one piece of work, so it was silent when a sentence ended just then.
It was not the core, the bridge or the disk: the same holes are there in a bare WebKitGTK window with a small server that answers at once.

## Where the time went
WebKitGTK 2.50.4 (GitHub's AppImage) and 2.54.3 (Fedora 44), on a laptop with other work on it. One piece of work each:

| What | How long | Of it |
|---|---|---|
| The book is opened | 0.95 to 1.6 s, the first time up to 2.4 s (2.50.4) | React makes the blocks 0.16 to 0.3 s (first time 0.75), style 0.17 to 0.33, layout 0.45 to 1.2, painting 0.04 to 0.2 |
| Other letters | 0.55 to 1.0 s | style 0.16 to 0.22, layout 0.33 to 0.65 |
| Another theme | 0.2 to 0.45 s | style only. Half of it because of the meta tag `color-scheme`: whenever it is written, WebKit styles the whole page again, also with the same value |
| Another width of the text (window, rail in a narrow window) | 0.3 to 1.3 s | layout only |
| The rail beside a text that has room enough | nothing | the text is only moved |
| Words that are searched for | nothing | the marks were already made in slices |
| **Any variable on the page's root, also one that nobody uses** | 0.16 to 0.6 s | style: variables are inherited, so WebKit goes through all elements |

Two more things made every small change dear, also the one from sentence to sentence: the whole text was one list of 6,684 blocks, and each was `position: relative`, for which a browser keeps a layer. One small layout took 11 to 34 ms, now 2 to 5.

## The cure
- **Sections.** The text stands in sections of about 16,000 letters or 60 blocks (`utils/textSections.ts`, `TextSection.tsx`), plain boxes without any effect on the layout. React compares sections, not blocks, when playback moves.
- **Each section has the look and the width for itself.** `writeLook(element)` (`hooks/appearance.ts`) writes paper and letters on the page's root and on every section. A change on the root ends at the sections, because they say the same things themselves. Their width is written in pixels, taken from `[data-text-width]`.
- **One loop builds and changes them** (`hooks/openText.ts`): what is in view at once, then from the view outwards, about 12 ms of work, then a pause of 40 ms while somebody listens and of 4 ms while it is silent. The same loop puts the text on the page when a book is opened. `useSectionedText.ts` sees to it that the sections somebody goes to are there: the place in the book, a chapter, an open card.
- **What the reader looks at doesn't move,** although the text above it grows. A page scrolls by whole pixels, so `[data-text-width]` holds the fraction meanwhile; without it the lines trembled. While somebody scrolls, the text above waits: moving the page would end the scroll.

**Why not `content-visibility` on the sections:** layout falls away and typing stays quick (the old fault came with thousands of such boxes), but React's part and the style of all stay (0.15 to 0.4 s in one piece), and the page jumps when one scrolls up into text that was never laid out. 2.50.4 has no scroll anchoring at all.
In Chrome and Firefox the blocks keep `content-visibility: auto`, as before.

## For whoever changes how the text looks
1. A new value (letters, lines, spacing, paper, "quiet") goes into **`writeLook(element)`**, as an attribute or a variable, and its setting into `LOOK_SETTINGS`. Several at once go through `asOneLook` (`changePageLook` does it). That is all: what is in view changes at once, the line that is read stays, the rest follows in slices.
2. Its rule in the stylesheet must work on **any** element (`[data-theme="dark"] { … }`, not `:root[data-theme="dark"]`), because it stands on the sections, too. What the text inherits from such a value is said again on `.section` (`color`, `font-size`; letters, line height and spacing belong there, not on `.article`).
3. **Never change a variable on the root alone.** One that `writeLook` doesn't write goes through the whole book in one piece. The same goes for one on any other element around the sections, as the `article` (`look-panel.md`). If the text doesn't need it, give it a fixed value on `.section`, as `--strip-height` has. For the same reason a narrow window is the attribute `data-narrow` and not a media query.
4. The width of the text is different: change it on `.article` (its `max-width`) inside `changeText`, or let it change by itself. The loop sees the new width and passes it on.
5. **A web font costs one long piece of work, 0.9 to 1.3 s on both versions,** when it arrives while a book is open, even one that nobody uses yet. And once the page has one, every change of the window's theme costs that, too. So fonts come only when they are wanted, all together, and when the voice has room for it (`whenVoiceHasRoom`, `page-look.md`).
6. Code that looks for blocks or sentences asks `firstTextBlockBelow` and `textBlocksBetween` (`utils/blocksInView.ts`), and calls `showBlock(blockIndex)` before it goes to a place that may not be built yet.

## Measured afterwards (2026-12-26)
**In the real window,** with a silent loudspeaker that is recorded. Short sentences are read, one a second, so one ends during everything that is done with the big book. The clips were there already. Old and new page in turns, three times each; the longest silence and the middle one, in seconds. A row with several actions shows the worst of them:

| | 2.50.4 before | now | 2.54.3 before | now |
|---|---|---|---|---|
| nothing is done | 0.19 / 0.18 | 0.16 / 0.15 | 0.16 / 0.14 | 0.22 / 0.18 |
| the book is opened | 2.20 / 0.87 | 0.23 / 0.20 | 1.14 / 0.91 | 0.26 / 0.23 |
| larger letters, and back | 1.12 / 0.94 | 0.33 / 0.19 | 0.60 / 0.21 | 0.28 / 0.20 |
| dark theme, and light | 0.97 / 0.19 | 0.67 / 0.33 | 1.15 / 0.34 | 0.33 / 0.25 |
| window 960, 660 and 1200 px wide | 1.08 / 0.60 | 0.36 / 0.20 | 1.14 / 0.37 | 0.32 / 0.22 |
| words are searched for, and the field closed | 0.18 / 0.18 | 0.52 / 0.18 | 0.42 / 0.19 | 0.26 / 0.22 |
| back to the library | 0.25 / 0.18 | 0.16 / 0.15 | 0.22 / 0.20 | 0.25 / 0.14 |

The laptop had a load of about 7 on 16 threads. At a load of 28 (2.50.4) opening made holes of up to 2.9 s before and 0.3 s now, letters up to 5.6 s before and 1.7 s now (measured with a pause of 16 ms; that is why it is 40 now).

**Letters changed every four seconds for 80 seconds,** the worst case. Longest silence of about 75, in two turns: 2.50.4 before 1.94 and 1.93 s, now 0.99 and 0.73 s, with nothing done 0.49 and 0.51 s. 2.54.3 before 1.14 and 0.61 s, now 0.20 and 0.35 s, with nothing done 0.18 and 0.37 s.

**In the bare window:** a narrow window (under 720 px) and back took 0.5 to 1.9 s in one piece, now 0.06 to 0.14. A key pressed in the search field is drawn after 6 to 16 ms (2.50.4, before 16 to 42) and 16 to 44 ms (2.54.3, before 17 to 51).

**It looks the same:** a book with every kind of block, seven states (themes, three letter sizes, three window widths), five places each. All 35 pictures are equal in Chrome 159 and in 2.54.3. In 2.50.4 it is 34: in one, the old page stood 32 px further down. Lines, page numbers and signs stand where they stood, but for 0.03 px;
only the old page left some bookmark signs 3.5 px off their line after a change of letters.

## What is left
- **All of a long book is there later than before,** although one sees and uses it sooner. What is in view is there in one short piece of work; the last page of 1,000 comes, on a busy laptop, after 1.5 to 5 s instead of 1.1, and after 5 to 9 s while the voice reads.
  Whoever goes somewhere meanwhile finds that part. Only "select all" takes no more than what is there. `SLICE_MS` and the two pauses in `openText.ts` are the place to choose otherwise.
- **The window's own theme** (the shell sets it when the theme is changed) makes WebKit style the whole page again, 0.12 to 0.23 s in one piece. The page can't avoid that; the longest silence after a change of theme was 0.67 s. Since then it waits for a sentence that is long enough (`page-look.md`).
- **A jump over most of the book** is one piece of 0.3 to 0.5 s as before: all sentences in between become "read". The voice changes its place there anyway.
- Not tried: Windows, Safari, and a computer that is really slow.
