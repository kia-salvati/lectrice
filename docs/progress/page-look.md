# How the page looks: papers, letters, lines, spacing, width (package W5a, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §2.1 to §2.5, §2.8; contract §4. The values, colours and contrasts that computer and phone share stand in `shared-cases/page-look.json`. The panel "Aa", its rows in the settings and the quiet paragraphs come with W5b.
**With the usual values the page is the one of before,** pixel for pixel. How a long book takes a new look without silencing the voice: `long-text.md`.

## For the panel
| What | Where |
|---|---|
| Read all of it | `usePageLook()` (`hooks/pageLook.ts`): paper, letters, lines, spacing, width, quiet |
| Change one or several | `changePageLook({ lines: 'wide' })`, `changePageLook(READY_PAGES.airy)`. However many change, the text is laid out once |
| The names, in their order | `PAPERS`, `LETTERS`, `LINES`, `SPACINGS`, `WIDTHS`, `READY_PAGE_NAMES` (`utils/pageLook.ts`) |
| Which ready page is marked | `readyPageOf(look)`, null when it fits none |
| Text size in percent | `textSizePercent(px)` (`utils/textSize.ts`), the setting is `textSizeSetting` as before |
| Some words as the book shows them | `font: var(--text-size)/calc(1.6 * var(--line-factor)) var(--text-letters)` with `--letter-space` and `--word-space`, as `.preview` in the settings has it. A sample of a paper that isn't chosen: `data-paper` and `data-theme` (`shownThemeOf`) on any element |
| Quiet | `quietSetting` is stored and in the backup, nothing shows it yet. The colour is `--quiet`, on every paper. Switching it on or off changes the whole text, so that belongs into `writeLook` as an attribute, and `quietSetting` into `LOOK_SETTINGS`; from paragraph to paragraph only the one that is read and the one before it change |

## How it is built
- **`writeLook`** writes on the page's root and on each section: `data-theme` (`light` or `dark`), `data-paper`, and the variables of `shapeVariables` and the text size. All of them each time: one that a section lacks would come from the root, and a change there would go through the whole book.
- **A paper** is `[data-paper="…"]` in `tokens.css`, on top of Light or Dark, which give every colour it doesn't set. Messages are black and white on the strong papers. There `--line` is a grey between: 3:1 to the paper, as it is the only edge of a panel, and 3:1 to the accent, as it is the track of a progress bar.
- **OpenDyslexic at 88 %** is `size-adjust` at the font, not a smaller text size: code, page numbers, signs and the room between paragraphs keep their size. `--line-factor` (0.88 × 1.15 = 1.012 for it) is on the height of every line that is read, also titles, notes, footnotes and captions.
- **`--letter-space` and `--word-space`** are in em and stand on the paragraph, so each counts in its own letters. Code, page numbers and buttons don't get them.
- **The bookmark signs** are measured again when a section gets a look (`placeSignsAgain`): with other letters a sentence may begin in another line of a paragraph that is as high as before. In Chrome signs stood up to 24 px off after a change of the size alone, before.
- **The page numbers** follow the height of the lines (`PageMarker.module.css`).

## Stored
`lectrice.paper`, `.letters`, `.lines`, `.spacing`, `.width`, `.quiet`. Without a paper that is known the old `lectrice.theme` counts, so nobody sees a change. `lectrice.theme` is never set by itself: it follows the paper (Cream, Strong: light; Black, Strong dark: dark) for the window's title bar and for an older version that is started again.
`public/theme.js` makes the same choice before the first paint; a test holds the two together.

In a backup `theme` is the nearest of the four old names, which has "black" for Black; the page's own `lectrice.theme` has no black, because older versions of the page would take it for "system". `page.paper` wins over `theme`. `screenOn` of a phone is passed over.

## Fonts
`frontend/src/assets/fonts/atkinson-hyperlegible/` and `opendyslexic/`: four files each as released, `OFL.txt` beside them, held by SHA-256 in `tests/pageLook.test.ts`. Sources and commits: `docs/fonts.md` in `lectrice-android`. OpenDyslexic is wide: about 45 letters in a line of the usual width. Some of its capitals (H, M, U) are heavier than the others; that is so in the released file.

**They are fetched when they are wanted, not at the start** (`prepareLetters`, `hooks/appearance.ts`): at the start for whoever has chosen other letters, else when some are chosen. **The panel that offers them calls `prepareLetters()` when it opens,** so that they are there when one is pressed.
Loading both for everybody at the start was built first, and it costs little there. But as soon as a page has a font of its own, used or not, from a stylesheet or from a script, WebKit lays out the whole open book in one piece whenever the theme of the *window* changes. Everybody who goes from light to dark would have paid for it:

| The window's theme changes, book of 1,000 pages, one piece of work | without a font | with fonts in the page |
|---|---|---|
| WebKitGTK 2.50.4, bare window | 0.19 to 0.32 s | 0.8 to 1.46 s |
| 2.54.3, bare window | 0.11 to 0.32 s | 0.5 to 0.95 s |
| 2.50.4, the desktop app | 0.4 to 0.9 s | up to 3.7 s |

All eight are loaded first and put into the page together, because each one that is added costs such a piece of work, too: 0.9 to 1.1 s once. After that a change between them is seen in 35 to 60 ms.

## Work that can't be cut into slices (`player/voiceRoom.ts`)
Fonts that are added and the window's theme are the two things that `openText.ts` can't do in slices. `whenVoiceHasRoom` does them at once while nobody listens or the book is short (20 ms for each section of the text), else while a clip is heard that has long enough to go. For the letters, which somebody waits for, the beginning of any sentence will do after ten seconds.
The window's title bar waits longer, if need be until a pause: the page itself has its new colours by then (`useWindowTheme`).

## Measured (2026-12-26, laptop with a load of 5 to 25 on 16 threads)
**The real window,** recorded, a book of 1,000 pages on the screen while another one is read. "Before" is the page of `601753b`. WebKitGTK 2.50.4 and GStreamer 1.20 (GitHub's AppImage), and 2.54.3 with 1.28.10 (Fedora 44). Longest and middle silence in seconds; the pauses of the book itself count, too (up to 0.85 s; the row "nothing" for 2.54.3 now is two minutes long, the others half a minute).

| | 2.50.4 before | now | 2.54.3 before | now |
|---|---|---|---|---|
| nothing is done, short sentences | 0.60 / 0.51 | 0.52 / 0.46 | 0.50 / 0.29 | 0.85 / 0.75 |
| dark, and light again | 0.98 / 0.57 | 0.47 / 0.45 | 1.13 / 0.82 | 0.82 / 0.77 |
| nothing is done, ordinary sentences | 0.59 / 0.33 | 0.56 / 0.33 | 0.59 / 0.31 | 0.57 / 0.21 |
| the first other letters, with their fonts | | 0.26 | | 0.39 |
| dark, and light again; now with fonts in the page | 1.24 / 0.60 | 0.65 / 0.56 | 0.69 / 0.54 | 0.63 / 0.53 |

**One change after the other, every three seconds, short sentences:** letters, Cream, lines, spacing, width and ready pages, 14 changes three times over, in two turns.
2.50.4: 0.79 at most in one turn; in the other five of 42 were 1.2 to 1.7 s, close together, and it didn't come again. 2.54.3: 0.79 and 1.10. The book's own pauses are up to 0.85 s here. No piece of work was over 150 ms, but for the fonts (0.7 s, at the beginning of a sentence).
**A change is seen** 21 to 231 ms after the key, on 2.50.4 with a voice that reads.

**The start:** without other letters nothing is loaded. With all eight fonts loaded at the start (tried): there after 75 to 220 ms, before the first page, which comes after 420 to 650 ms (without 410 to 580); 2 MB more memory.

**The look:** five widths, seven sizes, two themes, two places each, against the page before, in Chrome 159, 2.50.4 and 2.54.3: all 140 pictures are equal in Chrome and in 2.54.3. In 2.50.4 it is 134: in six, at the smallest letters and the top of the book, one of the pages stood 32 px further down, with the same pixels otherwise. The test scrolls there while the text is still being changed, and the page before does that by itself, too.
All 81 mixes of letters, lines, spacing and width at 200 % in windows of 1200, 720 × 540 and 400 px: nothing is wider than the window, every bookmark sign and page number is level with its line, in all three.

## Not tried
Windows, Firefox (`size-adjust` of a font that a script loads: without it OpenDyslexic would be larger there), a system that turns dark by itself while a long book is read (WebKit's one piece of work then comes when it comes), readers with weak eyes or dyslexia.
