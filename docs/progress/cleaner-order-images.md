# Cleaner: reading order and images (2026-12-20)

Branch `feature/cleaner-order-images` (local, not pushed), from `main` at `517771a`. Spec: `docs/2026-12-20-images-spec.md`.
Mockup for the user to choose from: `design/2026-12-20-images-options.html` (recommended and built: A, "In the column").

## The order check
`cargo test -p lectrice-infra --test pdf_order -- --ignored --nocapture` compares every block with two references: the order the
PDF draws its text in, and poppler's `pdftotext`, which works out the order from the page by itself. It counts blocks that are
misplaced, scrambled (their own text jumps back), missing or doubled. `LECTRICE_ORDER_PDFS` adds files, `LECTRICE_ORDER_DETAILS` writes
each finding. `pdf_generated` does the same for generated PDFs with invented text and always runs.

Misplaced / scrambled / missing / doubled blocks, before (`517771a`) and after. Book F is the tester's sixth book, printed from a browser.

| Book | Blocks before → after | Against the drawing order | Against poppler |
|---|---|---|---|
| A | 2311 → 2280 | 0 / 0 / 0 / 0 → 0 / 1 / 0 / 0 | 0 / 1 / 4 / 2 → 0 / 2 / 4 / 2 |
| B | 977 → 975 | 0 / 0 / 0 / 0 → 4 / 0 / 0 / 0 | 4 / 0 / 2 / 0 → 0 / 0 / 2 / 0 |
| C | 3589 → 3279 | 2 / 0 / 0 / 0 → 3 / 1 / 1 / 0 | 12 / 6 / 3 / 1 → 9 / 3 / 4 / 0 |
| D | 2781 → 2782 | 0 / 0 / 0 / 0 → 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 → 0 / 0 / 0 / 0 |
| E | 3378 → 3365 | 1 / 0 / 0 / 0 → 1 / 0 / 0 / 0 | 4 / 89 / 86 / 17 → 4 / 89 / 86 / 17 |
| F | 4543 | 7 / 5 / 1 / 0 (not measured before) | 4 / 4 / 2 / 0 (not measured before) |

The findings left were looked at one by one. They are not blocks in a wrong place, except the formulas named at the end:
- Books B, C and E against the drawing order: blocks the PDF draws late and the cleaner now puts where the page has them.
- Books C and E against poppler: tables and listings that poppler reads column by column and the cleaner row by row.
- "Scrambled" in books A and F: a footnote mark or citation was taken out between two phrases that repeat on the page, which
  confuses the check. The paragraphs themselves are whole and in order.

## What was wrong, and the general fix
| Cause | Fix (module) |
|---|---|
| The cleaner followed the drawing order blindly | `reading_order`: columns, then "above before below" and "left before right"; the drawing order decides every choice the page leaves open |
| Turned pages and sideways text were read in raw PDF coordinates | `page_frame` (infra): every page is turned upright first |
| Paragraphs ended at a column's end, at a figure, or on a slightly short line | `assemble`: columns and figures are like page breaks; a line is short only if the next word would have fitted |
| Header rules ignored size, place in the book and whole sentences | `bands` |
| A page with a "References" outline entry was wholly treated as a bibliography, so its body text was silent | `page_roles`: a section that starts below other text leaves that page alone |
| Nothing recorded what was taken out | `CleanedDocument.removed`: every removed line with a named rule |

## The tester's list (C1 to C21)
| Id | Status | Notes |
|---|---|---|
| C1 turned pages | fixed | also pages whose text is set sideways without `/Rotate` |
| C2 drawing order | fixed | only where the page contradicts the drawing order; otherwise the PDF's own order stays |
| C3 interleaved columns | fixed | a page number between the columns no longer cuts their last lines |
| C4 tables | mostly | drawn grids and ruled rows are read cell by cell; other tables by the white space that runs down them. Left: in a table without lines, cells of several lines are shown line by line, and two columns set almost without a gap share a cell (`office-table-rowspan.pdf`) |
| C5 raised footnote marks | fixed | marks are taken out and no longer cut or move text. A mark drawn inside a line's own text box is removed too |
| C6 lost letters | fixed | see "Lost letters" below |
| C7 citations, reference lists | fixed | taken out. `[12]` goes only when the document has a reference list; without one it stays, unspoken |
| C8 raised `1,2` | fixed | |
| C9 cut paragraphs | partly | `citations-superscript.pdf`, `inline-code.pdf` and `three-columns.pdf` are still cut where a sentence ends on a short line |
| C10 merged paragraphs | partly | large type is fixed. A line that starts with `“` after a finished sentence is as often the same speaker in the same paragraph as a new one, so without a gap or indent it is left as it is |
| C11 chapter title at the page top | fixed | |
| C12 repeated sentence | fixed | a whole sentence is never taken for a header |
| C13 hyphens at line ends | partly | a hyphen goes only with proof: the book writes the word without it, neither half is a word of the book, or the second half is a bare ending (`slow-ly`). `gar-den` in a short text keeps it |
| C14 words run together | fixed | beside a drop cap, and before italic text |
| C15 code not recognised | fixed for code with braces | three or more lines in a row that end in `{`, `}` or `;` are a listing in any font. Python or YAML in a proportional font still reads as text |
| C16 header on two pages, number near the text | fixed | |
| C17 bytes before the header | fixed | the web page refused it, not the core |
| C18 images, words in figures | fixed | see below |
| C19 spaced letters in a heading | fixed | PDFium marks the spaces it only infers; the gaps tell where a word ends |
| C20 drawn bullets | fixed | |
| C21 lost paragraph | not a fault | in `justified.pdf` the paragraph runs off the bottom of the page itself. The app keeps more of it than poppler does |


## Lost letters (C6)
What PDFium gives for a ligature, measured on 29 small PDFs (Type 1, Type 1C, Type 3, TrueType, CID TrueType and CID CFF fonts):

| Font says | PDFium alone | Now |
|---|---|---|
| a complete `/ToUnicode` map, or names like `ffi`, `uniFB03` | right | right |
| names like `f_f_i`, `T_h` | the bare character code, dropped as a control character | right |
| Type 3 font without a map, any name | bare codes for the whole text | right |
| glyph numbers (Identity-H) without a map, font file with names or a character map | bare codes: wrong letters | right |
| a map that lists a code twice, once as zero (a real book does) | the zero | right |
| letters that are drawn blank (`ligatures.pdf`: its font has no such glyph, so the page shows gaps) | nothing at all | right, from the map or `/ActualText` |
| a name that says nothing (`g14`), nothing else known | the bare code | `�` in the text, not spoken, counted in the log |

How (`infra/src/pdf/unicode_maps`): PDFium saves the PDF in memory, `hayro-syntax` reads the font dictionaries of that copy, the font
file and the Adobe glyph list name the glyphs, and the completed maps are appended to the copy, which PDFium then reads. The stored
PDF is not changed. The second parser only sees what PDFium wrote (no packed objects, no encryption), because it has no limit of its
own for unpacking; font files and maps are unpacked with a limit.

Why `hayro-syntax` and `ttf-parser`: both MIT or Apache-2.0 and pure Rust, so Windows and Android need nothing extra. `lopdf` (MIT) was the
alternative; it brings about 20 more dependencies. The core now needs Rust 1.92.

A second fault was behind cut words (`of fice`): the letters of one ligature glyph share a place and were taken for separate words.

In the real books: 2 lost ligatures in book D (one page) and 2 words cut at a ligature in book B, all right now. Book C has 268 glyphs
without a mapping (bullets of the Symbol font, read correctly). Unidentified glyphs left in the five books and book F: 0.
Cost: 0.1 to 1 second more for each import of a whole book on the laptop, not measured on a phone.

Not covered: Type 3 bitmap fonts of old LaTeX files name glyphs only by number (`a14`), so their ligatures get the mark; telling them would
mean comparing shapes. A soft hyphen (U+00AD) at a line end is reported by PDFium as a plain one.

A third fault: some books draw every letter by itself. Where two equal letters overlap (`ff` in `stuff`), PDFium drops the second as a
shadow. Nine pages of book A lost letters this way, among them the six of the tester.

## Report 2 and the phone report
| Id | Status | Notes |
|---|---|---|
| N1, N2, N4, I1 picture on the wrong side | fixed | a line counts as below a picture when it is in its column, not only when it overlaps it |
| N3 picture swallows text | fixed | frames around text no longer join a picture |
| N5 three columns drawn backwards | fixed | |
| N6, I5 boxed notes as code | fixed | in a book set in a fixed-width font, small type that reads like prose is prose |
| N7, N11 powers and indexes | fixed | pieces drawn apart go back into the gap of their line |
| N8 real hyphens removed | fixed | see C13 |
| N9, I3 letters torn out of a caption | fixed | |
| N10, I2 book C tables | fixed | pages 22, 43, 51 and 66, and book F page 94 |
| N12 notes at a chapter's end | fixed | silent notes with their number; the short `Footnotes` lists too |
| N13 card over the panel | fixed | measured in Chrome at 34 window sizes and settings; not looked at in the desktop window |
| N14 cut paragraphs | mostly | the quote on book F page 198 and margin notes are whole. In book F, 98 pieces of list items were cut off where a wrapped line starts with a capital or a citation, because its bullets are drawn shapes; fixed. See C9 for what is left |
| N15 table with a picture in a cell | fixed | the table and its picture are both shown |
| N16, N17 | fixed | |
| N18 strip of the line above in a picture | fixed | looked at the picture: clean edges. Rules under links are left out of pictures |
| N19 to N22 | not done | progress text while a book is cleaned again, old audio files, exports of a removed book, `• 1.` |
| Book F pages 227, 286, 329 | not a fault | grey text boxes without a picture; all their text is there |
| Phone: empty PDF | fixed | "... is empty. Download or copy it again and try once more." Not seen on a phone |
| Phone: memory | improved, not proven | the cache was already bounded (24 MB at most) and lets go of pictures that scroll away; pictures are now decoded at the size they are drawn instead of up to four times as many pixels |

`pdf_order` has a second check over the real books: no picture on the wrong side of its text, and no word lost that both PDFium and
poppler read. It finds 0 faults in all six books. With the old placement rule put back it names 14 pages, so it does catch this fault.

## Import time
On the laptop, two runs each, nothing else running, before and after (seconds; peak memory of the process):

| Book | Before | After | Memory before → after |
|---|---|---|---|
| A | 8.8 | 3.0 | 94 → 160 MB |
| B | 1.4 | 1.0 | 85 → 110 MB |
| C | 3.1 | 2.0 | 69 → 100 MB |
| D | 16.7 | 5.4 | 229 → 304 MB |
| E | 4.8 | 3.8 | 95 → 125 MB |
| F | 5.5 | 4.3 | 162 → 286 MB |

Nearly all the time went into writing the picture files. They are written on up to four threads now, and a photo no longer goes through
PNG first. PDFium still draws on one thread. Showing the text before the pictures are ready would save the rest, but the saved
document would then have to change after it is opened. Not measured on a phone.

## Limits for hostile PDFs
One deadline of 5 minutes covers reading, cleaning and drawing. Limits for one font map, one page's characters and the blank-glyph check are
in the code beside each limit; `pdf_hostile` covers them. Figures wait until an encoder is free: at most five drawn ones are in
memory. A failed import deletes the pictures it wrote.

## Found in the tester's second set (`r2-*.pdf`, before its report)
Fixed: three columns drawn from the last to the first were read in the wrong order; margin notes landed inside sentences; captions side by
side were one caption; the end of a footnote on the next page was read as text; a row at the top of a page fell out of its table.

Open: in `r2-office-article.pdf` a diagram drawn by an office program is not found and its labels are read as text.

## Images
Checked over real HTTP with the five books: every figure rendered, served, and its file name matches its hash.

| Book | Figures | Files | Disk use |
|---|---|---|---|
| A | 176 | 176 | 36 MB |
| B | 52 | 52 | 4 MB |
| C | 138 | 138 | 10 MB |
| D | 202 | 201 (one picture used twice) | 89 MB |
| E | 78 | 78 | 8 MB |

Compared with the tester's list (`expected-images.json`), every figure and full-page image is covered. The remaining differences are
boxes cut differently, plus one repeated icon of book B that is left out as decoration.
The web page was checked against the real server in light and dark: place, caption, viewer, focus after closing.

## Together with the desktop fixes
`fix/desktop-qa` (remove a book, export space check and pause, clearer model messages) is merged into this branch. All suites and the
order check were run again after the merge. Removing a book takes its image files too: tested in the core's storage, in the desktop's
removal test, and over HTTP.

## What the shells need
- **Desktop:** `figure_source` in `Adapters` (done on `lectrice-desktop`, branch `feature/images`). The CSP stays as it is: the page loads
  images through its API client and shows them from `blob:`.
- **Android:** see `lectrice-android`, branch `feature/images`.

## Still open
- The open parts of C4, C10, C13 and C15 above, N19 to N22, and the diagram in `r2-office-article.pdf`.
- The local book fixtures (`backend/test-data`, not in git) of books B and E must be written again with `LECTRICE_REGEN_FIXTURES=1`.
- Formulas: raised and lowered letters of an equation can come out next to each other instead of in place (book F, 4 places).
- Full-resolution photos make the library larger (book D: 89 MB of images for a 51 MB PDF). A lower resolution is one constant.

# Round 5: general layout rules, footnotes, word-processor PDFs

## One page layout or a collection of rules?
Asked before coding. The step that finds text columns was sound: it held on all real books. Two things around it were not. Regions didn't
know which part of the page they fill, so pictures were placed by a second guess over the whole page, which a title confused. And
where the page showed separate boxes, the drawing order still decided.

So it is one layout now, not a rewrite: the page is cut into regions, each with its area (`reading_order`), columns inside a region, then the
order inside a column. Pictures take their place from the same regions (`figure_places`, which replaces the page-wide guess). The
drawing order still decides where the page leaves a choice, because it is right in tables and side notes.

## Book G (a study guide of about 1,000 pages, exported from a word processor)
**What was wrong in the released version:** the program writes the labels of its drawings after the page's text. The released version dropped the
drawings and kept every label as a paragraph of its own, at the place where it was written: under the next heading, or at the end of
the page. Options of questions ran together, and wrapped questions were cut in two.

**Why the chapters looked wrong:** their titles are drawn as pictures. The file has no outline and no text with the titles at that place, so
the chapter list had none of them.

**Tags.** The file is tagged. Its tags name the same headings in the same order as the cleaner finds them, so they add nothing here. They
don't help with the faults above either: the labels are tagged as plain paragraphs, also after the text. Many tagged PDFs have worse
tags, so the cleaner doesn't read them.

**Before and after**, against poppler's order of the same pages:

| | Released (0.4.0) | Start of this round | Now |
|---|---|---|---|
| Blocks out of place | 358 on 111 pages | 156 on 59 pages | 22 on 18 pages |
| Pictures shown | none | 542 | 430 (small signs beside tips no longer count) |
| Chapters in the list | 0 of 28 | 0 of 28 | 28 of 28, each on the first page with text after its opening |
| Headings also named by the tags (1,101) | 1,090, in order | not counted | 1,085, in order |

The first two columns and the third were counted by a script on the saved books. The stricter `pdf_order` still lists 41 to 70 blocks: mostly short
answers that repeat on a page, and pages whose texts lie over each other in the PDF itself. About 60 pages were compared by eye, among
them chapter openings, boxes, tables and question pages. Still wrong there: tables whose header has two lines, and one page where a
wide table runs off the page.

Book G and the tester's sixth book run in the gate with `LECTRICE_ORDER_PDFS`. All seven books: no picture out of place, no word lost.

## Documents made for this round
30 invented documents from Chrome, LibreOffice, groff and cairo were written before the first fix, and 10 of them kept aside. The first look at
those 10, after the rules were finished: 5 right (1 at the start of the round). Two of the other five lost a picture; that is fixed, so 7 are right
now, but they no longer count as unseen. Left: Persian text (out of scope), a table without lines whose names run into the next cell,
and paragraphs cut after a short line in narrow columns. The tester's third set: 28 of 45 files match their expected text word for word (16 before);
of the others, 9 still have a real fault.

## Import time
Two runs each with the build lock held, reading, cleaning and pictures (seconds; peak memory of the process):

| Book | Start of round | Now | Memory now | Pictures on disk |
|---|---|---|---|---|
| A | 3.1 | 3.1 | 156 MB | 33 MB |
| B | 1.1 | 1.1 | 110 MB | 3 MB |
| C | 2.1 to 2.3 | 2.2 to 2.3 | 101 MB | 9 MB |
| D | 5.6 | 5.6 | 302 MB | 84 MB |
| E | 4.0 to 4.1 | 4.1 | 124 MB | 7 MB |
| F | 4.4 | 4.5 to 4.8 | 287 MB | 17 MB |
| G | 24.4 to 28.1 | 20.3 to 20.4 | 388 MB | 50 MB |

A phone needed two to three times as long as the desktop in the tester's runs, so book G should take about 40 to 60 seconds there, far from the
limit of 5 minutes. That is an estimate; nothing ran on a phone.

## Footnotes
- **Where a note stands:** right after the nearest block before it that carries its mark, also when that is on an earlier page. Without a
  matching mark it stays at the foot of its page's text. Notes that a book prints as a section of their own stay in that section.
- A page of notes, or notes at the top of a page, are only taken as notes when the text before them has a raised mark with that number.
- Small notes in the margin are footnotes too, at the end of their page.
- The switch changes neither sentences nor their ids, so no new import and no new audio is needed, and the reading place holds.

## Resume after a kill on the phone
The build the tester had wrote the place at the end of a window of five seconds, so a kill within five seconds of a new sentence went back
one sentence. Since `fdb3e2e` it is written as soon as a sentence starts. A test now checks the saved place every 100 ms while
sentences play. What is left: a kill during the write itself, or within a second of a quick skip.

## Not done
- Right-to-left text: dropped by the user, English PDFs only.
- Nothing ran on a phone or on Windows.

## Test builds
Linux AppImage, Windows installer and Android debug APK, all from the core at `ef77790`. In the AppImage, with a data folder of its own: three files imported
through the real dialog, book G in 24 s, every picture file there, notes with their marks and the switch on the screen, and a book marked as cleaned by
version 8 was cleaned again when it was opened.

# Round 6: the tester's fifth report

## What changed
| Report | Status | How |
|---|---|---|
| F1 switch while playing (desktop) | fixed | Changing a read-aloud switch rebuilt the playback order, which loaded the current sentence into the player again: it paused, and since the sentence counted as loaded nothing started it. A sentence already in the player now stays. Same path for "Read code & tables aloud". The phone rebuilds its media items, which keeps playing (the tester heard it work); one path serves both switches there |
| N5-1 section name over the page | fixed, 172 of 175 | Book G names its section beside the page number: a name that changes with each section, so it never repeats enough to be proven. It goes when it stands where proven headers stand and names the section of its page, or when the program set it down in the page in exactly the headers' font and size, alone (no line beside it starts where it starts) and starting with a letter or digit. The last three are cut short in the PDF |
| N5-2 body text taken for footnotes | fixed | A numbered note at the foot of a page needs its number raised earlier in the text. Book G: 7 notes → 1; the other books keep every note |
| N5-3 tables merged with chapter headings | fixed | Grids of one width are not joined over text that crosses their column border, and the lines of a drawn grid are no rules of a table without lines |
| N5-4 objectives table missing | fixed | A page of lines ending in numbers is contents only when its title or running head names the contents, a contents page came at most two pages before, or most entries name headings of the book. The 205 words are back; the rows read as items with their chapters |
| N5-5 wide table on p. 179 | not done | Header on two baselines, a "continued" line and the caption inside the table, a second table glued below: the stretch logic of tables without lines needs more than a rule |
| F2 powers | fixed | A raised number after a number, a formula, one letter or a unit is spoken unless a footnote has that mark, and read "10 to the power of 6", "m squared", "minus 3". A lowered smaller number is shown as an index (`2000₈`) and read "2000 base 8", "log base 2", "H 2 O". Book G: 55 powers spoken |
| O1 questions in two columns, slide boxes | fixed | Two sides are columns also when the PDF draws one whole side first and their rows either don't line up like a table's or both hold items and wrapped lines. Left edges seen once are tried as gutters |
| Contracts | fixed | Clause numbers (`2.3 The…`) start list items, except on table rows |
| Code-heavy document | fixed | A code font is the body only when under 30 % of the text is in another font |
| Drawing without a frame | better | A curve or slanted line joins a drawing from 16 points. Book G: three drawings now keep their labels (one is the tree the tester named) |
| Tables without lines | mostly | `r5-table-no-lines` reads as tables; header rows of some stay outside |

Cleaner version 10.

## Gates
- Order check (`pdf_order`, seven books): no picture out of place and no word lost in any book. Books A to F give the same counts as at `125c338`
  (within a block). Book G: 41 → 68 "misplaced" against the drawing order. 23 of the new ones are headings whose small copy (the removed running head)
  the check had matched before; the others are paragraphs now joined over a removed head, appendix headings now standing between their tables, and
  `(continued)` marks. None is a block a reader would find out of place.
- `toc_books` fails on book C (389 entries, 390 expected). It fails the same way with the sentence builder of `125c338` and a cleaned book C that is byte for
  byte the same as at `125c338`, so it predates this round.
- The local book fixtures were written again into this worktree's own `backend/test-data` (the main checkout's are untouched).

## Unseen set
14 invented documents (Chrome and LibreOffice), written and kept aside before any fix of this round, in `backend/test-data/unseen-r6/` with the
expected blocks beside each. Judged once, at the end, as a reader:

| Document | A reader's verdict | Round 5 code on the same file |
|---|---|---|
| answer key (tables under unit headings) | right | right |
| exam questions in two columns | right | questions mixed |
| two boxes side by side | right | right |
| tutorial with long listings | right | right |
| study-guide objectives table | right | nothing left |
| notes from a yard (boxes that start with a number, one real note) | right | right |
| word-processor pages with a running head | right | right |
| contract with hanging clause numbers | acceptable: clauses whole, section titles read as list items | clauses cut at line ends |
| ferry timetable over two pages | acceptable: rows in order, header row outside the table | same |
| table without lines | acceptable: header row outside the table | nothing left |
| sidebar box beside paragraphs | acceptable: the box comes after the paragraphs beside it | same |
| drawing without a frame | acceptable: picture kept, two labels above and below it read as lines | same |
| powers and indexes | **not acceptable**: `10⁻³` is shown and read as `10-3`; a letter index (`xᵢ`) runs into its letter. The other powers are right | powers silent |
| three bordered cards side by side | **not acceptable**: each card is taken for a picture, so its heading and items are shown inside it and never read | same |

12 of 14 acceptable, 7 exactly right. Both faults are open: a raised minus is not joined to its power, and bordered boxes of short lines count as
drawings.

## Import time
Book G through the real dialog of the AppImage, each build in a fresh sandbox of its own, nothing else running: round 6 took 23.75 and 23.32 s, the
round 5 build 23.25 and 23.78 s. No slower.

## Test builds
Linux AppImage, Windows installer and Android debug APK, all from the core at round 6's last commit, in the test folder with "round6"
in their names. In the AppImage, with a data folder of its own and the sound in a silent sink: book G imported, and on a document with notes "Read
footnotes aloud" flipped five times and "Read code & tables aloud" twice while it played: each time the sound and the reading place went on (recorded
from the sink), and the switches ended in the states the flips gave.

## Still open
N5-5 (the wide table), the two unseen-set faults (a raised minus, bordered cards of short lines), book C's `toc_books` count, and from report 5: P15,
S5-1, S5-2.

# Round 7: what was left after round 6, and the phone checks

## What changed
| Report | Status | How |
|---|---|---|
| Text in a frame shown as a picture (cards, tip boxes, framed lists) | fixed | Bullets drawn as small shapes are letters of their list, not pieces of a drawing: that alone turned framed lists into "callouts". A group made only of boxes that hold sentences or list items is no figure; a box joined to others by an arrow still is. Searched every book and test file for text inside pictures: the cards, the newsletter box and the list with pictures were the cases; what is left in book G is real diagrams (speech bubbles, a role chain with icons, a cloud stack) |
| Raised minus (`10⁻³` shown and read as `10-3`) | fixed | A raised run with a sign, or letters after a number or one letter, is shown raised (`10⁻³`, `m⁻¹`, `2ⁿ⁻¹`; a fraction as `e^(x/2)`) and read as a power ("10 to the power of minus 3", "e to the power of x over 2"). A short lowered run that touches its base is an index (`xᵢ`, `xₙ₊₁`, read "x sub i"). Touching raised pieces are one run. Ordinal endings and footnote marks are left as they were |
| Book G wide table (p. 179) | partly | The table's first row shares its baseline with the running head; the whole line went as a header and the row was lost. Such a line is split into cells and only the head goes. The table itself still breaks up: the page sets its running head, caption and "continued" marks inside the table's area, and tables are found before headers are known |
| Book G objectives table | not changed | Each objective's second line starts under its number, so it reads as a numbered list with chapter numbers, which is what it shows now |
| Drawing labels outside the box | fixed | A label in the small type of the words inside a drawing, within its width and up to 40 points over or under it, belongs to the picture |
| Header rows of tables without lines | fixed | A line of short texts set apart from the rows (bold or another font), right above a table, is its header, also over two lines and over right-aligned numbers |
| `toc_books` on book C (389 against 390) | expectation was wrong | book C splits one long title over two outline entries; the cleaner joins them into the printed heading, so 389 is right. The local `expected.json` of this worktree now says 389 (gitignored, never tracked). The book fixtures copy is gitignored too: nothing of it is tracked. Book D's fixture tests failed since round 6 because a contents page must name the book's headings; the outline's titles count as headings now |
| Page-top section names in book G | fixed, 2 more | A displaced running head may name a section that starts on its page even when another starts there too (2 pages). A third candidate is a line of command output, not a head |
| Body text taken for a note in book G | not done | The first row of a table at a page foot; its number and its text land in separate lines, so no simple rule tells it from a note |
| A long table decides the body text | fixed (found in the unseen set) | Table rows are left out of the body's size when running text outside tables holds a fair share |

Cleaner version 11.

## Phone checks of round 5
- **Link closed with "clip length" (H1):** a voice change cancels every item, also one whose clip is already on its way. The phone read its chunks
  against a text length of zero (10 seconds), so any longer clip ended the session. Cancelled items now get the bound of any clip (120 s). The
  longest sentence of the seven books has 968 characters: 97 s at a slow 10 characters a second, inside its own bound. A proxy test stalls the link,
  cancels and heals: it failed before the fix.
- **Export sounds partly different (sentences 19, 46, 52):** Kokoro through sherpa-onnx is not stateless. A fresh engine gives the same samples with 4 or
  8 threads, but the same sentence made a second time on the same engine differs in detail and is 5 ms longer. The export reuses the clips already made
  for listening; the three that differ were made fresh by its own engine. Same words, other random detail. There is no seed in sherpa-onnx's Kokoro
  config, so this stays.
- **Audiobook of a re-saved copy refused:** matching by text is sound and safe. The file's map holds a hash of every spoken sentence; a file whose map names
  another document is followed when at least 90 % of its sentences are found in order in this book, so it speaks this text. A crafted map can only
  mis-time the highlight, as it already could for its own book. Below 90 % it stays "another book".
- Phone app (Android repo): Settings from the empty library, voice and footnote switch go on without repeating the sentence, the view stays on the
  current sentence, an installed model is not installed again, import can be cancelled and leftovers go at start, and the S3 texts.

## Gates
Order check over the seven books: no picture out of place, no word lost; books A to F as in round 6; book G 68 "misplaced" against the drawing
order, as in round 6. Hostile PDFs and time limits pass. `toc_books`, book fixtures, all suites, clippy and fmt pass.

## Unseen sets
14 new invented documents (Chrome, LibreOffice and cairo) in `backend/test-data/unseen-r7/`, written before any fix of this round and first cleaned at the
end: 11 right, 2 acceptable (a LibreOffice subscript `CO2` not lowered; the short lines of two price cards run together), 1 not acceptable (a long table
made the prose around it headings; fixed after the verdict, see the last row above). Round 6's set at the end: 13 of 14 right, the sidebar box still
comes after the paragraphs beside it (acceptable).

# Round 8: the tester's seventh report

## What changed
| Report | Status | How |
|---|---|---|
| O7-1 boxes side by side, lists mixed (S1) | fixed | A drawn box that holds text and has text or another box beside it is a region of its own (`frames`): read whole, boxes in rows when their rows line up, else column by column, placed among the page's text like a figure. Its lines never join another box's text; tables without lines never reach over its edge; its own lines give its column. Left alone: a box alone in its band, a highlight inside a line, boxes that touch (cells), single labels of a diagram |
| T7-1 / G7-1 box text as pictures or tables | fixed | Boxes that stand apart, each with a sentence, a list item, lines set one under the other or a phrase, with only arrows, bullets or step numbers between them, are text (cards, slide and process boxes, a framed total). Dots and dates beside the rows of a list mark it (timelines). A ring drawn as two circles is one bullet. A number alone in a box is no heading |
| G7-2 Writer frame above its heading | fixed | A box comes after a heading beside its top |
| N7-2 book G tables | mostly | A grid with rules only around its body gets a row per name; a wrapped line of a later cell set off its column stays in the table; two lists side by side, the second shorter, stay one table; a table the rules missed (text laid over its rows) is read row by row. Book G pp. 178-180, 275, 300, 773 are tables now; p. 993's header cells still partly small notes |
| N7-3 drawing labels | fixed | Labelled boxes that touch in rows of other layouts are a drawing (p. 271); labels just under or over a drawing join it (p. 256) |
| N7-1 powers | p. 328 fixed, p. 993 not | A number of one digit and one or two more is a power when the sum proves it and the plain reading is false; an exponent printed after a number whose last digit is the base gets that digit. p. 993 prints "2x" flat at full size: nothing on the page tells it from 2 times x |
| V7-1 voice change (desktop) | fixed | The player keeps the playing sentence of a document whatever voice made it; the new voice starts with the next sentence, the current one is not made again |
| A7-1 audiobook of a re-saved copy (phone) | fixed | When the map names a book not in the library, the import tries the 50 most recent books; the core's rule (90 % in order, three different sentences) decides |
| M7-1 desktop import | fixed | Cancel reaches a running import (between steps, every 4 MB of the unpack); an installed model imported again changes nothing and says so |
| S7-4 phone mark | fixed | The computer icon shows also while preparing or catching up |

Security notes §11: a late cancel refreshes the phone's model list; the link's clip bound counts digits and number signs as
spoken words (both sides); a phone reads at most 6 million characters of a PDF.

Cleaner version 12.

## Gates
Order check over the seven books: no picture out of place, no word lost; books A to F unchanged; book G against the
drawing order 68 → 64 misplaced, 22 → 17 scrambled, 34 → 36 missing, 2 → 0 doubled. Hostile PDFs and time limits pass (in
the suite). All suites, clippy and fmt pass; Android lint passes; one Android unit test (an endless import stream) fails the
same way on the unchanged code here (temp space), so it is not from this round. Book G through the real dialog of the
round-8 AppImage: 23.75 s (round 6: 23.3-23.8 s).

## Unseen sets
14 new invented documents (`backend/test-data/unseen-r8/`: posters, slides, invoices, timelines, step guides, study guides),
written before any fix and first cleaned at the end: 11 acceptable. Not acceptable: a horizontal timeline (years above a
line read as one heading, events as a table), a word-processor study page (a box of powers of 10 with raised exponents
read as a table with the exponents on the wrong rows; an exam tip inside it), and an SVG packet header whose field names
are read as one loose line. Round 6's set: 14 of 14 acceptable (the sidebar box now comes before the paragraphs beside
it, and is read). Round 7's set: 14 of 14 acceptable.

# Round 9: the tester's eighth report

## Import time
Measured the same way twice, on a quiet machine (load under 1): the release `lectrice-api clean` command runs the app's own
pipeline (text, cleaning, sentences, pictures) and logs each step. Book G at round 6's code: 19.9 s; at round 8 with the
security commits: 20.0 s, the same output. So neither round 8 nor `3f96641` made it slower; the tester's 44.6 s (and 41.4 s
for the round-7 build on the same run) came from a machine under load. What costs the time: 11 of the 20 s are reading the
text, and 7 of those 11 were PDFium building each page's tag tree, which walks the tags of the whole document every time a
page opens (pages times tags). The cleaner never reads tags, so text and figures are now read from a copy whose catalog says
the PDF is not tagged. Book G: 20.0 s → 7.85 s (reading 10.9 → 2.7 s, pictures 7.3 → 4.5 s), byte-identical text, JSON and
pictures; the other books and 300 test files give the same text. Limits stay as they were; a test with 8,000 tagged pages
reads inside a 3 s budget and fails without the fix. Updating an older copy is a new import plus a save, so it gains the same.

## What changed
| Report | Status | How |
|---|---|---|
| Import got slow | fixed (it wasn't round 8) | see above |
| Text lost in pictures (cards, tiles, a totals box, Impress process and timeline, horizontal timeline) | fixed for the tester's files | The shared reason: round 8 asked every box to prove it held prose (a sentence, a list mark, a phrase, lines with one left edge). Cards, tiles, totals and dates hold short centred or right-aligned words. Now only boxes that a line or an arrow joins to another box (worked out once a page) must prove it; a box nothing joins holds text unless a figure caption names it. Lines sharing a left, centre or right edge are set as text; an arrow in the gap between two boxes is a connector whatever its size; an underline lies under words. A row of dates in boxes over the boxes of their entries is read date by date with its entry; a narrow column of smaller text is measured on its own lines (no note box) |
| NOTE boxes of book G pp. 111, 792 | not fixable | `pdftotext` finds none of their words: the note text is drawn as image strips and glyph outlines, with no text layer. It can only be shown as a picture; reading it would need OCR |
| Tables pp. 179, 993, row p. 180 | not done | no time left this round |
| Pictures cropping body text, notes split in two, a list item cut at a page break | not done | |
| Sentences cut at a number (p. 338 "64.") | fixed | a wrapped line that starts with a number goes on with the line above when the number would not have fitted at its end (measured on the paragraph's own lines) or the line ends on a comma. Also joins "Figure 8.1.", "page 92." and "(2)" in books A, B, C, E |
| 4 running heads saved as note boxes | fixed | a line in the heads' exact font and size, alone, that repeats a part of other pages' heads (between separators, without page numbers) goes; one piece in the heads' font is enough (a word in italics) |
| Three process boxes on one line read as one sentence | fixed | boxes side by side that each hold a phrase of three words or more are regions of their own |
| Note boxes spoken | decided | notes, tips, warnings and sidebars are the author's text and are spoken in place; only footnotes follow the switch. Already one rule: the core's `playback_order` serves desktop, phone (FFI) and exports, the web mirrors it. Written into the tester's rules as R2.2c |

Cleaner version 13.

## Gates
Order check over the seven books: no picture out of place, no word lost; books A to F as in round 8; book G against
the drawing order 64 misplaced, 17 scrambled, 35 missing (36 before), 0 doubled. All the tester's round-8 files read in order
with nothing hidden.

## Unseen sets
14 new invented documents in `backend/test-data/unseen-r9/` (plan cards, KPI tiles and a chart, an order with a framed totals
stack, feature tiles, timelines in months, drawn and alternating, an Impress process slide, a word-processor page with NOTE and
WARNING boxes whose sign is a picture, a drawn dashboard, drawn step cards, callouts with SVG signs, a catalogue grid, a study
page with boxes side by side), written before any cleaner fix of this round and first cleaned at the end: 8 exactly right,
3 acceptable, 3 not acceptable: a month timeline set as plain text (months on one line, events as a table), a dashboard whose bar
chart is placed between its first and second tile, and callouts whose SVG sign letter is read before "Note:" and whose last line
is cut off. Rounds 6, 7 and 8 sets: output unchanged from round 8 (14/14, 14/14, 11/14 acceptable).

## Test builds
Linux AppImage, Windows installer and Android debug APK from the core at this round's last commit, in the test folder
with "round9" in their names (round 7's deleted, round 8's kept). The AppImage in fresh sandboxes of its own, virtual display, sound in a
silent sink: book G through the real dialog in 10.6 s and 10.6 s; the round 8 AppImage on the same machine right after: 22.9 s. A
library made by the round 8 build, opened with round 9: book G updated (cleaner 12 → 13) in 8.6 s. The desktop's tests, clippy and fmt
pass (one test still called the model copy without its new stop argument; fixed), and the Android app lint passes.

# Round 10: the tester's ninth report

## What changed
| Report | Status | How |
|---|---|---|
| T9-1 pull quote floated beside the text (S1) | fixed | Two rules of one width with lines one under the other between them (no row of several pieces, no rule that goes on into the next cell or meets a line down its side) are a box of their own, read whole where it stands. A sentence over several lines of such a box is a paragraph, not a heading (also fixes a round-7 magazine quote) |
| T9-2 vertical timeline, years with the wrong events (S1) | fixed | Three or more dates in boxes of one width stacked down a line: each is read with the text that starts beside the line from that date down to the next, on either side, until text crosses the line. Text set flush right (each line further in, the sentence going on in lowercase) is one paragraph |
| T9-3 cycle of four circles half pictures (S2) | fixed | A small textless shape beside a box of text, less than half its size, is a connector (an arrow pointing on), so the boxes are text. Three to twelve boxes round an empty middle, not a grid, with lines or arrows among them and no text between, are read clockwise from the top |
| T9-4 bar chart on a dashboard missing (S2) | fixed | A row of chart bars inside a panel among text panels is a figure of its own (the bars and the lines that touch them, not the panel) |
| N7-2 book G p. 179 table | mostly | Lines that only go on with cells of the row above (first two columns empty, or one cell in lowercase) join that row, so wrapped notes read with their row. The rows of p. 179 now read whole, left to right; one row is still split by the reading order (its first column is read apart) |
| N7-2 book G p. 993 tables | fixed | Between rules, a header of three or more cells of a few lines each is one row, also when the rows under it hold only names; a heading between two rules starts the next table; not in a row of labelled boxes under a figure's caption |
| N7-2 book G p. 180 a row as a picture | fixed | A thin rule far wider than the drawing beside it (a table's last border, drawn cell by cell) is no part of that drawing, and a table row (three or more cells under those of a row nearby) is a picture's label only beside it. The row is table text; its second line ("8 … 30 Meters …") is still a row of its own |
| N9-1 sentences cut at a number or web address (pp. 224, 483, 844, 946) | fixed | A line's size is measured without its web addresses (often set 0.5 pt smaller), so a paragraph goes on over them. A number at a line start starts no item after a line ending on an article or a preposition (English only), after a paragraph's indented first line, or under the text of an item whose line ends on a comma. p. 241 "(VLANs)." not done |
| N9-2 table rows split (p. 267) | fixed | the row joining above |
| N9-3 picture labels shown as text (p. 459) | fixed | Lines between a figure's caption and its drawing, in a typeface of the drawing's own words (not the body's) and over it, are its words, also when they are sentences; also pp. 173, 446, 478, 722 |
| N8-2 pictures that include body text (pp. 452, 238, 733) | p. 452 fixed | The zone under a caption ended at the next text of the caption's own reading region only; now at the next text under it in any region. pp. 238 and 733: the figure box doesn't reach the text in the cleaned output, so the cause is not found here |
| T9-5 notes split in two (pp. 326, 713) | fixed | the web-address size rule (also p. 922 and every "please see …" note of the book) |

Cleaner version 14.

## Gates
Order check over the seven books: no picture out of place and no word lost in any book. Against the drawing order: A 0/0/0/0,
B 4/1/0/0, C 2/2/1/0, D 0, E 1/0/0/0, F 2/8/8/0, book G 61/17/34/0 (round 9: 64/17/35/0). The new "scrambled" in B and C are a
credits block and two pattern tables now read row by row. All suites, clippy `-D warnings` and fmt pass.

## Unseen sets
14 new invented documents in `backend/test-data/unseen-r10/` (pull quotes floated left and framed in a word processor, vertical
timelines with years on the left and drawn alternating, cycles of three circles and five Impress ellipses, dashboards with a line
chart and a pie, running text whose lines start with addresses, decimals and web addresses, ruled and plain tables with wrapped cells,
drawn note boxes, a figure with label lines over it, a note over a page break), written before any fix of this round and first cleaned
at the end. **7 right, 7 not acceptable**: two order faults (a timeline whose years stand in a column of plain text is read years
first, then all events; a pull quote floated inside the second of two CSS columns is read across the title as headings), the two
cycles and a dashboard of tiles with a line chart are pictures with their words inside, a drawn NOTE box's label stands apart
and a TIP's sign letter is glued to its label, and the second lines of numbered items are cut off. So the round's rules hold
for the layouts they were made from, not yet for their relatives. Rounds 6, 7 and 9 sets: output unchanged; round 8's vertical
timeline now joins its wrapped events.

## Test builds
Linux AppImage, Windows installer and Android debug APK with the PDF worker, from the core at this round's last cleaning
commit and the desktop and Android `feature/images` heads, in the test folder with "round10" in their names
(round 8's deleted, round 9's kept). The AppImage in fresh sandboxes of its own (data folder of its own, virtual display, sound in
a silent sink, nothing else running): book G through the real dialog in 10.61 s and 10.61 s (round 9: 10.6 s), 11 657 blocks. A
hostile PDF (1.9 MB of packed objects that unpack to about 2 GB) with the whole session capped at 6 GB: "This PDF could not be read
safely" after 41.7 s (the worker hit its memory cap), the app stayed up and the next PDF opened in 0.84 s. Core, desktop and
Android-side tests, clippy `-D warnings` and Android lint pass; `cargo fmt --check` of the desktop reports one import order in its
composition root (the PDF worker's code, not changed here).

# Round 11: the tester's tenth report

Branch `fix/round-11-cleaning`, on `feature/cleaner-order-images` at `27e5d69`. Each cause was proven on the page before the change.

## What changed
| Report | Status | Cause, and the rule now |
|---|---|---|
| N10-1 book G p. 446 (S1) | fixed | The legend was found as a table, but its rows went back among the text, and the paragraph wraps so close beside it that row and line became one. A found table with running text beside it is a box of its own, and never the words of the picture over it. The same for a block without any lines that the text wraps around (`floats`): the line above or below runs across its place |
| T10-1 footnotes (S2) | fixed | Not the raised number: notes were only looked for up to 0.88 of the text's size, and these are 10 points under 11. Up to 0.97 they need their mark raised on the same page; as large as the text, a short rule over them too. Three or more had become a table first: `1`, `2`, `3` each with a sentence right after it is a list |
| T10-2 terms and dates (S2) | fixed | White space down the page was all a table needed. Two columns without header and rules whose right one holds sentences that wrap are terms with their text (`term_lists`): each term, then its paragraphs, spoken |
| T10-3 groff manual (S2) | fixed | The PDF library leaves out the space after a wide letter when words are close: the gap decides now. Ghostscript also writes spaces of no width inside words: they go. `with-` / `out` joins (a list of closed English compounds). Titles after a short line are headings; typewriter lines as large as the text are code |
| N7-2 pp. 179, 481, 994 (S2) | fixed | p. 994: rules are cut at the page edge, the words are not; and only the header stands between rules, so the rows under it were loose. p. 481: rows a hair further apart than allowed. p. 179: two tables over each other, a cell a little lower than its row, two pages with other margins. Also right now: pp. 103, 275, 303, 312, 357, 392, 401, 477, 732, 790, 904, 917, 921 |
| p. 481 header row lost in round 10 | fixed | `e135a49` (the build before it shows the picture, its own doesn't): a long rule no longer joins the small drawing beside it. Right for p. 180, but only that rule had made the two low images of the header high enough for a picture. See the next row |
| N10-2 p. 166 (S2) | fixed | A flat image with no text on it is a line of text as pixels: a picture where it stands. Also the header rows on pp. 170, 300, 312, 330, 481, titles on pp. 550, 594, 816, and two lost code lines of book A (pp. 390, 397). No OCR |
| N10-3 p. 277 (S2) | fixed | One field name had six words, the limit was four; one in five may be longer. The check runs for ruled zones too (p. 371), and for a caption under the drawing |
| T9-5 (S3) | fixed in both files | The dot of the drawn `!` was taken for the bullet of the second line; the `i` in its circle ran into the note |
| T10-4 (S3) | fixed | Page numbers needed three pages to be proven; two are enough when there are only two. The number may stand left on one page and right on the other |
| N10-4 pp. 105, 128, 594, 733, 881 (S3) | fixed | The NOTE sign is drawn in 13 pieces and was only decoration when alone. Its pieces go before figures are looked for, so it is gone from every page (15 pages still had it: Q9-1) |
| N9-2 p. 267 aloud (S3) | fixed | The sentence splitter took `0)` for a list number. Each row of a table is read by itself |
| N9-2 p. 401 (S3) | fixed | Cells a little above their name belong to it |
| N9-2 pp. 281, 443, 925 (S3) | not done | Program output without a prompt on its page, set like the text: nothing general tells it from short paragraphs or a table |
| N9-4 p. 516, N8-3 p. 907, G8-1, p. 241 (S3) | fixed | A heading line may end on a comma when the next goes on in the same type. An item goes on over a line that starts in lowercase, with a bracket or a long number |
| C9-1 pp. 206, 415, 893 (S3) | fixed | Lines that start with a prompt, and those close under them in a type that is not the text's, are code |

Cleaner version 16.

## No harm done
Seven books and every known set, before and after. No word lost or doubled, no figure out of place (`pdf_order`). Books B to F: unchanged.
Book A: p. 94 (a table title in typewriter type joins its listing) and the two lines above. Book G against the drawing order: 61 → 53 misplaced,
17 → 13 scrambled, 34 → 28 missing. Words change place only inside tables (each to its row) and on p. 446. Pictures 418 → 413: 15 NOTE signs
go (on p. 881 with the chapter's photo, which every other chapter page already leaves out as decoration), 10 pictures come. Sets: 25 of 376
files change, all for the better or equal: the reported ones and 13 with a relative of a fixed fault. No poster, slide or dashboard does.

## Gates
All suites (with hostile PDFs), clippy `-D warnings` and fmt pass. 24 layout tests on invented text (`cleaning_layouts`); 21 fail on the base, the
others hold rules that must not change. Import of book G, same machine, five runs each in turn: 8.26 s before, 8.32 s now (one import; +0.7 %).

## Unseen set
16 new book-like documents in `backend/test-data/unseen-r11/` (Chrome 5, LibreOffice Writer 3, cairo 3, groff with Ghostscript 2, and 3 from a small
typesetter that writes no spaces, as TeX does), written before any fix and first cleaned when the rules were done: **12 of 16 acceptable**.
Not acceptable: a map with its key under it (no picture), a header diagram with its caption below (shown as a table), and both groff files
(one word split in two; also in the base). The base gets 6 of 16. All four were fixed after the verdict with general rules, and nothing else
changed but a header diagram in round 8's set and the wrapped first cells of one of the tester's tables; a set seen once is no longer
unseen, so 16 of 16 now proves nothing.
Small faults that stay: a legend without lines has its first row apart; a term alone on its page runs into its text; the head of
a chapter's only second page is spoken.
The set and the rules have one author, so relatives of the tester's faults are over-represented.

# After round 11: pages that cost too much, and numbers that are none

The rules of round 11 were tried on made-up PDFs, and some cost far too much. Each cause was first rebuilt and shown on the old code. No real
book has such a page.

## What changed
- **Numbers.** A PDF can have a place that is infinite or no number at all, which no rule can compare. `cleaning/places.rs` handles that once,
  before any rule. A place too far off is brought back to 1 000 000 points, and a missing edge is where the text starts. Text without any usable
  place or size is **kept**, in drawing order, as a silent note after its page: PDFium calculates with fewer digits than other viewers, which may
  well show it. A drawing without a place is left out, as nothing can be cut out of the page for it.
- **Rules that grew faster than their page:** wrapped blocks, the entries of a list of terms (each now reads its own text only), signs, a map over
  its key and the boxes of a drawing. The guard below found one more, older: the columns of a long table without lines. More than 100 columns is
  no table (the widest real one has 10).
- **Limits.** 30 000 texts on a page and 1 000 000 in a document, then `PdfTooComplex`. The fullest page of the seven books and all test sets has
  242 texts (124 times less), the longest book 49 055 (20 times less), the longest test file 79 466. The cleaning takes up to 2 kB for each text;
  when that is more than the share of the free memory a PDF worker would get, the import ends in `NotEnoughMemory` before it starts. The phone
  can't tell its free memory: its `PdfLimits` needs a lower `max_texts` of its own.
- **Lost text.** Type of a negative size, turned back by the text matrix, was read as a page set upside down, letter by letter, and dropped as a
  stamp. No text of the books or sets is set that way.
- **Pictures drawn later:** the try and its 60 seconds count once the reader is free, and a later try begins in the middle of what is left.
- **A saved book always opens.** When it can't be cleaned again, it opens as it was saved, and the next opening tries again.

A check for Cancel inside a page isn't worth it: no page within the limits needs a second on this laptop.

## The guard
`cleaning_growth` (10 to 13 s) cleans pages full of each of 25 layouts the rules look for: one page, the largest page allowed, and twelve pages of each.
Then 40 mixtures with odd numbers and a document of 3 000 pages, all from fixed seeds. Limits: 2.5 s of processor time and 600 MB. Every word must
come out exactly once. On the code of round 11 it fails for the numbers, the wrapped blocks, the terms and the signs. The map rule stays just under
its limit there (1.9 s on the largest page allowed). **A rule for a new layout needs that layout added there.**

## Gates
All suites (979 tests), clippy `-D warnings` and fmt pass. The cleaned documents of the seven books and of all test sets (427 files) are the same
byte for byte, so the cleaner version stays 16. Import of book G, in turn with the version before: 12.3, 12.3, 13.0 and 12.6 s before; 12.4,
12.2, 13.0 and 12.4 s now.

# Round 12: the tester's eleventh report

Branch `fix/round-11-cleaning`, on `acb379e`. Each cause was proven on the old code before the change.

## The rule for a block beside text
A legend, a small table with its caption, a list of facts or a short listing can stand left or right of a paragraph, with a frame, rules, shades or
nothing, and there can be several on a page. One module now says so for all of them: `cleaning/beside_text.rs`, in place of `floats.rs` (blocks without
lines) and of rules in `frames`. What a reader sees, and the rule:

1. **A strip of white space** runs down between two things, up and down as far as no line of the text crosses it.
2. On one side **running text** goes on line under line, in the typeface and size of the page's text.
3. **The next line over or under it is wider.** It starts at the edge of that text and runs over the place of the block: the lines are shorter only
   beside it. When the whole paragraph stands beside the block, three other lines of the page can show that.
4. The other side holds a drawn table or two rows and more, and no second column of the same text.

A table with sentences in its last column looks the same, but there each row stands beside a line that starts anew, under one that had room for another
word. So a block needs a sentence that goes on over the crossing line (no table has that), or rows that don't keep to such lines.

What follows from it:
- The block is a box of its own. No table is looked for across it, and the lines beside it are never cells. The cells of its rows belong together
  however far apart they stand, and they are no terms with their text, also when some rows stand over lines that start a sentence.
- It is read before the paragraph that starts beside it. A paragraph that goes on is never cut: the block **waits** until it ends (`assemble`). The same
  holds for every drawn box and for rows of a table that came between two lines standing right under each other, and for a block at the top of a
  page where the sentence of the page before goes on. A line right over a block that follows closely on the one above it stays over it.
- The lines beside it have a column of their own, so a line that ends a sentence at the block's edge is full, and one to the right of the block is no
  indent and no note.
- When nothing shows that the text is wider elsewhere, the block is still kept apart, and its place on the page says when it is read.

## What changed
| Report | Status | Cause, and the rule now |
|---|---|---|
| T11-1 blocks beside text (S1) | fixed | Three owners, each for some looks: `floats` left out blocks in the type of the text and drawn ones, tables were looked for across text and block, and a box always cut the paragraph beside it. One owner now, see above |
| T11-3 notes `1)`, `a.`, `(a)` (S2) | fixed | Only numbers with a dot or nothing after them started a note, and only raised numbers were marks. Now letters and small roman numbers too. A list looks the same, so **every** such note needs its mark raised in the text (a letter on this page or the one before). The letter is shown small and not spoken |
| N11-1 pp. 50, 477, 917, 921 (S3) | fixed | p. 477: the second line of a name starts no row when its cells go on in lowercase. p. 50: numbers like those of clauses are names when a third column stands beside them. pp. 917, 921, also 922, 923: a short line set like the rows, at their left edge and in their pitch, is a row, also when its text runs over a border, but never a caption or a line of a paragraph that ends or starts there |
| N11-1 pp. 179, 931 (S3) | not done | Two tables printed over each other, and rows that the conversion ran into each other: nothing on the page tells the cells apart. p. 51 was not asked for: its rows are better, but the second line of one is now read aloud |
| C9-1 command output (S3) | 14 pages | A session goes on at the top of the next page in the same type, and after rows of cells. Prompts with a two-letter name (`R1#`), a folder with a space and `netsh …>` were not known. Fixed: pp. 349, 368-369, 375, 416-417, 442-443, 457, 544, 546 (the first one), 889, 891, 897-898 |
| C9-1 pp. 204-205, 372, 547, 895, 934 (S3) | not done | No prompt starts these: it stands at the end of a line of prose, or the book prints the output alone. Their type is that of its notes or questions |
| A page keeps 5 000 drawings | fixed | See below |

## Drawings
The fullest page of the seven books has 4 419 drawings. A page still gives its first 5 000 one by one. Those after them are no longer dropped: each
joins its neighbours on a raster of 8 points (`graphics_raster`), so a page gives at most some 9 000 more, and all that is drawn is inside one of them.
After a million in a document every page is joined like that. Only past 3 million in a document, or a million objects on a page, the import ends, with
`PdfTooComplex`. Before, those pages lost their pictures without a word.

The cleaner took more than 1 500 pieces on a page for one drawing, which could hold the whole page and was then no figure at all. They are now joined by
their place first, then grouped as always.

## The review
A second look at the finished code, with random pages: 4 000 made-up paragraphs with a block beside them, and new books printed by Chrome and Firefox. It
found relatives that were still wrong, one of them new in this round. None of the seven books and none of the older files has such a page: their
documents are the same before and after the review.
- **New in this round:** the last line of a paragraph right over a table, in the type and pitch of its rows, became its first row (`table_edges`), and
  so did a caption. The rows left out are now looked at together, and none is taken when they read on into the text.
- Columns of a block more than eight sizes apart; two rows between the heights of the lines; three short lines that each start a sentence; a drawn
  table whose caption is in the type of the text; a block at the top of the next page.

## No harm done
Before (`acb379e`) and after, by document: the seven books, 347 files of the tester, 86 of our own sets.
- **Books A to F: the same.** Book G: pp. 50, 51, 348, 349, 368, 369, 375, 416, 417, 442, 443, 457, 477, 544, 546, 888-891, 897, 898, 917, 921-923, all
  from the table above. 292 662 words before, 292 677 now. The words are the same ones, letter by letter; the 15 more are the marks between columns.
- `pdf_order` finds no lost word and no picture out of place in any book. Book G against the drawing order: 53 misplaced as before, 13 → 11 scrambled,
  28 → 27 missing. 413 pictures, the same ones.
- **Tester's files:** 15 differ. Thirteen of round 11 and its variants (T11-1, T11-3), one of round 10 (a sidebar no longer cuts its paragraph) and one
  of round 5 (a name of two lines is one row). No word is lost: numbers and letters of notes are shown small, and coloured squares are no bullets.
- **Our sets:** 2 differ, both better (a sidebar's paragraph is whole; the months over a timeline are its first row).

## Scores
| Set | Old code | Now |
|---|---|---|
| Round 11, book-like (22) | 17 | **22** |
| Its variants (11) | 3 | **11** |
| Round 10, book-like (23) | 23 | **23** |
| Poster-like of rounds 10 and 11 (8 and 6) | 6 and 4 | 6 and 4, not changed |
| New for this round, `unseen-r12` (19), the first time it was cleaned | 11 | **17** |
| Random books of the review, first time: 6 with 180 pages, a block or two on each | 110 pages | 166 |
| The same with 6 other books, after the fixes of the review | 111 pages | **180** |

Nothing that was right in round 10 or 11 is wrong now. The two of `unseen-r12` that failed: facts in the type of the text lost their last row to the
paragraph, and a table without any white space around it (TeX) was cut into rows of prose. Both were fixed with general rules, so 19 of 19 now proves
nothing. Of the 14 pages of the first six random books four are no faults of a book: its pages start with the same made-up sentence, which is taken
for a running head. In the 4 000 paragraphs the old code breaks 1 839, the new one 27.

What stays wrong:
- Blocks on both sides of the same lines; a small block that no line crosses, over or under it.
- Some rows of a block without lines can come apart, and a few are then read aloud. A caption inside the lines of its table is cut into cells.
- On a page with more than 5 000 drawings, a table whose lines are drawn after them is a picture: its words are seen, but they are no text.
- Book G: pp. 51, 179, 281, 925, 931 (tables) and 204-205, 372, 547, 895, 934 (output without a prompt).

## The guard
`cleaning_growth` has 34 layouts now, nine of them for the rules of this round. The new layout tests: 21 of 28 fail on `acb379e`, the others hold rules
that must not change.

## Gates
All suites (1 010 tests), the guard with its long tests, clippy `-D warnings` and fmt pass. Import of book G in turn with `acb379e`, four runs each, nothing
else on the lock: at best 11.80 s before and 11.85 s now, 19.75 and 19.95 s of processor time (+1 %). Cleaner version 17.

# Round 13: the last orders of round 12

Branch `fix/round-11-cleaning`, on `0a98060`. Each cause was proven on the old code, and the new test documents were written, before the first change.

## What changed
| Report | Status | Cause, and the rule now |
|---|---|---|
| T12-1 a picture beside text whose caption has no number (S1) | fixed | `beside_text` knew blocks of text and drawn tables only. A picture was placed later by its height, and only a caption that starts with "Figure 3" went with it, so its other words stood in the middle of a sentence. The picture alone cut the paragraph too, where a line ends a sentence at its edge. **A picture is now a block beside the text**, with the short text under or over it |
| T12-2 blocks on both sides of the same lines (S1) | fixed | Seen from the one block, the cells of the other were the ends of the lines between them, so the lines were no running text. **What stands behind the text no longer counts**, and the page is looked at again without the blocks that are found (three times at most) |
| Small blocks that no line crosses | fixed | Two rows beside one paragraph passed for a table with sentences: its first row starts beside the paragraph's first line. A table needs two rows that stand beside a line that starts anew |
| T12-3 notes with raised letters (S2) | fixed | A note began with a raised number, or with a letter and a sign (`a.`). Word raises the letter in the note as well and writes no sign. **A raised letter at the start of a small line** names a note under the same condition as `a.`: the text has raised the same mark, on this page or the one before |
| Book G, the page printed 233 (PDF page 301) (S3) | not done | The last row's two cells are one text in the PDF, a single space between them, and its second line is cut elsewhere. Nothing on the page tells where the first cell ends, so no rule can put the words right. It could only be silenced, and for that the end of the table would have to be found by its closing rule alone, on a page without its header |

What depends on these rules, and was changed with them:
- `assemble`: a picture waits like a box until the paragraph beside it ends. Nothing can stand between two lines that follow each other closely.
- `line_kinds`: lines beside a block at their left no longer say where the column of the page starts, and the edge of a block also holds for lines under it that keep
  to it.
- `figures`: words of the text between two pictures are no labels. A line of the text over a drawing that looks like a label is not cut off the rest of its sentence.
- `frames` and `figure_places`: boxes that start at different heights go in from the top, and no picture stands between the lines of a box beside it.

A caption without a number stays a paragraph, as under pictures over the full width: it is read aloud. Nothing on a page says for sure that it is a caption.

## No harm done
Before (`0a98060`) and after, by document: the seven books, 388 PDFs of the tester, 135 of our own sets.
- **Books A to F: the same.** Book G: only p. 365, where the picture beside a question no longer cuts it in two. No word lost or added, the same pictures.
- **Tester's files:** 16 differ. Eleven of round 12 for T12-1 to T12-3, one more of round 12 (all rows of a small table are in it now), four of rounds 2 and 3 (three
  paragraphs beside a picture are whole, one table has its header). No file is worse.
- **Our sets:** in the older ones only small tables whose first or last rows had come apart, now whole, and one poster-like page (a heading over its list).

## Scores
| Set | Old code | Now |
|---|---|---|
| Tester's round 12 with its variants (37 and 13) | 41 | **50** |
| New for this round, `unseen-r13` (14), the first time it was cleaned | 7 | **11** |
| Random books with pictures and blocks on both sides, used while the rules were written (4 with 30 pages) | 83 pages | 113 |
| The same with 4 other books, the first time | 82 pages | **117** of 120 |
| Made-up paragraphs with a picture, or with blocks on one or both sides (5 000) | 2 073 wrong | 110 |

The three of `unseen-r13` that failed: the words under two pictures in a row became one text, the last row of a small table came apart, and a page of our own making has one word far
above the rest of its line. The first two were fixed with general rules after that, so 13 of 14 now proves nothing. Nine of its 14 documents are relatives of T12-1 and
T12-2; by producer: Chrome 3, Firefox 3, cairo 3, Writer 2, and one each from Word, groff and our TeX-like typesetter.

What stays wrong:
- Text only two words wide between two pictures: some of it is taken for labels and only seen in the picture. No book has such a page.
- Two rows in the type of the text beside other lines; two rows beside two lines that both start a sentence.
- A paragraph of one full line whose next one is indented like it runs into that one (old, also without blocks).
- Book G: as after round 12, and p. 301.

## The guard
`cleaning_growth` has 38 layouts now, four of them for the rules of this round. Of the 11 new layout tests nine fail on `0a98060`; the other two hold rules that must not
change.

## Gates
All suites (1 189 tests), both guards, the long one of `cleaning_growth`, clippy `-D warnings` and fmt pass. Import of book G through the server, in turn with `0a98060`, four
runs each: at best 9.17 s before and 9.22 s now, 17.6 and 17.8 s of processor time (+1 %). Cleaner version 18.

# Round 14: the orders left after the tester's thirteenth report

Branch `fix/round-11-cleaning`, on `eff8126`. The new test documents were written before the first change and cleaned for the first time when the rules were done.
Each cause was shown on the old code first.

## What changed
| Report | Status | Cause, and the rule now |
|---|---|---|
| T13-1 a table with a caption at a page edge cuts the sentence (S1) | fixed | The assembler let only boxes, pictures and rows of tables wait for the end of the paragraph. A caption is an ordinary line, and so is a listing or a title: it closed the paragraph. And only the rest of one page was looked at, so nothing at the foot of a page could wait. **What stands between two lines of one sentence is now looked at as a whole** (`cleaning/between.rs`), to the next page, the next column, and over up to four pages full of blocks. It comes after the paragraph, together and in its own order |
| T13-2 photos in a right margin (S1) | fixed | Three rules. A picture alone beside text counted only when the lines run around it, so one in the margin was placed by its height as the right half of a page: after everything on its left. Its caption is small text beside the text, which is what a margin note is. And photos close under each other were one block. **A picture is in the margin when it is narrow, the text goes on past it and no line of the page runs there**; it is then read beside its lines, left or right, with its own words, each photo by itself. Notes without a picture stay notes |
| T13-3 questions with points at the right (S2) | fixed | `[3]` or `(4 marks)` was the end of its line, so the column seemed to end there: a full line looked short, a short one full, and close together the rows were a table. **The points are taken out before tables and lines are looked for, and put back at the end of their line**, whose text ends where it did. `1` and `Q1` without a dot are items when the lines below hang under the text and the next number stands at the same place |
| T13-4 a chronicle with remarks (S2) | fixed | A list of dates or terms ended at the first row with a third text. **Short remarks at the right of all lines belong to their entry** and are read after its text. Under the names of its columns it is still a table |
| T12-4 "(1)" with three sentences | fixed | `sentencex` keeps an item in one piece when its text starts with a number in brackets. The number is now left out of the search and given to the first sentence |

What tells a block that waits from text the sentence leads to ("he wrote:", a listing, "and closed the book"): a table, a picture or a box always waits. A listing waits only with a
caption, and text in another type only when the line over it is full. A heading larger than the text, a page that was left out, or a new sentence ends the paragraph as before.

What depends on these rules, and was changed or looked at with them:
- `frames` places a picture in the margin like a block that the text wraps around; `figure_places` does the same for one without words.
- `figures`: the lines of a caption under its first one are no labels of the drawing below, and a caption in the margin gathers no drawings further down.
- `open_tables` and `term_lists` know the numbers of questions. If the points stand beside rows of a real table they stay its column.
- `table_headers`: type as high as several lines came out twice in a header (old; the guard found it with the new layouts).

## No harm done
Before (`eff8126`) and after, by document: the seven books, 419 PDFs of the tester, 157 of our own older sets.
- **Books A to F: the same.** Book G: pp. 80/81, 408/409 and 790/791. In each a sentence that a picture or a table at the page edge had cut is whole.
- In none of these documents is a word lost or added, shown and removed ones together, and each has as many pictures as before.
- **Tester's files:** 17 differ, all better: 16 of round 13 with its variants, and one of round 2, whose picture now stands before the text beside it, as its answer sheet says.
- **Our sets:** 3 random books, 4 pages: a sentence whole that was cut, and three pictures beside their text, one of them with the words that had been a note.
- The comparison also found two joins of the first version that were wrong (book F pp. 347/348, a page of a random book): a full stop before the mark of a note ends its
  sentence, and more than two lines set like headings are no title of a block.

## Scores
| Set | Old code | Now |
|---|---|---|
| Tester's round 13 with its variants (18 and 14) | 14 and 3 | **18 and 14** |
| New for this round, `unseen-r14` (16), the first time it was cleaned | 4 | **12** |
| Random books with blocks at page edges (6 new ones, the first time): texts and blocks that are whole and in order | 561 of 650 | **631** |
| The same with photos and notes in the margins, left, right and changing | 169 of 178 | **173** |
| The same with questions, points, dates and remarks | 23 of 94 | **91** |

Twelve of the 16 of `unseen-r14` are relatives of T13-1 to T13-4; by producer: cairo 4, Chrome 2, Firefox 2, Writer 3, groff 2, our TeX-like typesetter 2, Word 1. The four that failed: a drawing beside a list in the
margin, with a caption of five lines, stood after its text; a log lost two entries' first lines, as the smaller initials stood a little higher in their rows; the last two rows of a small
table are one (old); a listing is read aloud, because the file sets it in the typeface of the text (a slip of ours). The first two were fixed with general rules after that, so 14 of 16 now proves
nothing. Of what fails in the random books most is a paragraph whose sentence ends exactly at the page end: nothing tells that it goes on.

What stays wrong:
- A caption without a number in the typeface of the text at a page edge still cuts the sentence: nothing tells it from a paragraph.
- A chronicle whose entries are mostly one line long is still a silent table.
- T13-5: a caption without a number is read aloud when it is not close enough to the picture to be a part of it.
- Book G: as after round 13, without pp. 790/791.

## The guard
`cleaning_growth` has 42 layouts now. The four new ones: photos in the margin, terms with remarks, questions with points, blocks inside sentences. Of the 16 new layout tests
(`cleaning_page_edges.rs`) ten fail on `eff8126`; the others hold rules that must not change.

## Gates
All suites (1 209 tests), both guards, the long one of `cleaning_growth`, clippy `-D warnings` and fmt pass. Import of book G through the server, in turn with `eff8126`, four
runs each: at best 9.37 s before and 9.45 s now, 18.1 and 18.2 s of processor time (+1 %). Cleaner version 19. Places and bookmarks of saved books move with their sentences, as before.

## Addition: looking ahead only once (2026-12-23)
**Cause.** What stands between two lines of a sentence is looked for over up to four pages, for each paragraph anew. In most books that ends after some lines. On pages of captions in the type of the text, each with one line under it, no search finds
an end, and each of the many short paragraphs goes through the same pages again.
**The rule now.** The assembler remembers how far it has looked in vain (`searched`). A stretch it hasn't seen is looked at to the end, as before; inside one that it has, the next paragraph's search stops after 200 items.
Only `assemble` looks ahead; `Between` and `continues` are as they were.

| Captions with a line under each, 9,400 texts a page | Before | Now |
|---|---|---|
| 5 pages | 18.0 s | 0.7 s |
| 40 pages | 321.5 s | 5.7 s |

**200 is far from any document.** Of 665 (the seven books, all sets of the tester and of our own) the longest search is 132 items, and the longest one again through a known stretch 78. A search that *found* its line there was 4 items long.
**No harm done.** The same 665, before, now, and without any limit: the cleaned documents are byte for byte the same, with what was removed. The cleaner's version stays 19.

**The guards.** New layout "captions in the type of the text, each with a line under it" (43 now), and `import_growth` also compares 54,000 texts on 6 pages with the same on 54, for every layout. Both guards fail on `8c5e16a`: over
2.5 s for one page of 30,000 texts, and 26.8 s on 6 pages against 3.9 s on 54.

`pictures_among` returns at once for a page with over 3,000 texts: nothing is placed beside so many, so its answer was never used.

# Round 15: drawings taken for decoration, small tables, and blocks in the middle of a page

Branch `fix/round-11-cleaning`, on `79b3fa1`. P14-1 and P14-2 are from the phone test, T14-1 to T14-3 from the tester's fourteenth report. The new test documents were written before the
change they are for. Each cause was shown on the old code first.

## What changed
| Report | Status | Cause, and the rule now |
|---|---|---|
| P14-1 six of seven drawings lost, their captions kept (S1) | fixed | Two rules together. All lines look the same to the cleaner, and all curves too, so the frame and the box of these drawings were "the same thing at one place of three pages" and went. The circles left over had one size on three pages, which made them the sign of a note. Page 7 kept its drawing because it stands at another height. **Where a drawing stands tells now**, see below |
| P14-2 six of seven small ruled tables read as text (S2) | fixed | PDFium gives two cells as one text (`Lamps 2 22`) when the space between them is less than 1.2 sizes wide. A drawn grid may hold one text in four that runs over its lines; here two of four did. **A line drawn in the space between two words parts them** (`pdf/cell_borders.rs`), and so does the place where the rules under two cells meet, when the table has no other lines |
| Dependents of P14-2 | fixed | A table without a rule over its first row lost that row once it was found by its lines: the row is taken in when it stands as high over its rule as the others do. A drawn table beside text counted as one row, so its caption could end up in a line of the text |
| T14-1 a table or picture in the middle of a page cuts a sentence (S2) | fixed | `between.rs` looked at page and column edges only; on the same page the next line had to follow at line distance. **The same rule holds in mid-page now, with more care**: only a table, a picture or a box waits, with a caption or under a full line, and only when the sentence goes on in lowercase. It stays where it is when the line over it ends the sentence, or names it at its end (`Table 3 shows`, `in the following`), and a listing always stays |
| T14-3 exam papers with rows of dots (S2) | mostly | The rows of dots to write on held more signs than the questions, so their small type was "the text" and each question a heading. Lines without a letter or number say nothing about the type now. A question with its points at the foot of a page also ran into the next one. Left: one part of `r14b-exam-subparts-answer-lines` is still two blocks |
| T14-2 a paragraph in two parts at five places of book G (S3) | 3 of 5 | pp. 489, 686, 728 (and 888, 991): a running head that the conversion printed in the middle of a page. A page of the book ended there, so a sentence goes on in lowercase as over a page end. Not done: pp. 461/462 (another indent on the next page) and 515 (a note box cut in two), where nothing but the words shows it |

**Since when.** P14-1: `f765efb` and `57c002b` (2026-12-20), never released: v0.4.0 has no pictures at all. P14-2, T14-1 and T14-3 are older: v0.4.0 reads all seven tables of the
test file as text.

## What is decoration
`cleaning/decoration.rs` is the only place that says so, for everything that comes on three pages or more:
1. A small drawing or picture with text beside it is the **sign** of that text and goes.
2. One with a **caption** stays, however often it comes.
3. So does one **between the lines** of its column, unless the same thing is mostly a sign in this book (the text of a note can be a picture itself). At the top of a page, with nothing
   over it, it is what it is on most other pages.
4. At one place of the pages, a piece goes when it is on three of them **no part of a drawing of the book**: one with a caption, or with something of its own (a piece or labels that the
   other pages don't have) where the text stands. So the axes of a series of charts and the squares of a chess board stay, and the logo, the rule under the head, the strip at the edge
   and the border of the page go.

## Did real books lose pictures?
**No.** All that the old rules left out was listed with page and size, for the seven books and all test sets, and pages of each kind were looked at:

| Book | Left out as repeated |
|---|---|
| A, C, E | thin rules, and in C marks of a few points |
| B | the bird beside 12 tips (38 × 50), the coloured strip at the edge of pp. 159, 161, 163, rules |
| D | the white page behind each page, shades behind lines of text |
| F | small numbers in circles (9 × 9) |
| G | the strip at the left of 50 chapter openers (189 × 666, one photo in three cuts), the same photo small beside the first lines of 24 chapters (108 × 106), the drawn sign of the notes on 150 pages, rules |

Of the older test sets none lost a picture either. A different photo on each opener was never touched, because pictures are told apart by their content.

## No harm done
Before (`79b3fa1`) and after, by document: the seven books, and 743 documents of the tester and of our own sets.
- In none of them is a word lost or added, and only the lantern guide has another number of pictures (1 → 7).
- **Books C to F: the same.** A p. 80 and B pp. 66, 69, 88, 90, 133, 139, 154: the same picture with its whole white frame, as the other pictures of B always had. G pp. 173 and 792: a
  picture with the rule over it. G p. 186: a line over a table that was in cells is cut at another place.
- G pp. 221, 437, 489, 686, 728, 888, 991: a sentence is whole that was cut (T14-1, T14-2).
- **Tester's files:** the lantern guide, a table of round 5 (`r5-word-like-docx-report`: three columns where it had two), the two files of T14-1 and the one of T14-3. All better.
- **Our sets:** in 35 random books small tables with rules under their cells are whole, or are tables at all: 5 243 rows of tables where there were 4 910. Their paragraphs are as before (1 166 of 1 260
  pages). In one (`edge2`, p. 10) a line that belongs to a caption now goes on into the next one (the caption was cut before).

## Scores
| Set | Old code | Now |
|---|---|---|
| New for P14-1 and P14-2, `unseen-r15` (12), the first time its pages were scored | 2 | **7** |
| New for T14-1, `unseen-r15b` (4), the first time | 1 | **3** |

By producer: cairo 3, Chrome 3, Firefox 3, our TeX-like typesetter 3, groff 2, Writer 1, Word 1. The rules were not changed after the scores. (A script cleaned the first set once before the rules were final; only the
number of blocks was seen, and its output was deleted.) All seven documents with drawings have all of them, and no sign or logo;
one counts as failed because the words "Diagram 3" are in the picture. The others: a table with columns under 12 points wide, three tables with one long rule under each row (see below), an
answer sheet that has a hyphen wrong (groff), and a line set very wide on purpose.

What stays wrong:
- **Small tables with one long rule under each row or none at all** (LaTeX `booktabs`, Word and Chrome with lines between rows only) and columns closer than 1.2 sizes: nothing drawn says where a cell
  ends. Parting texts at 0.9 sizes was tried: it makes tables of exam papers and changes more than 50 pages of the books, so it was taken back.
- A drawing without a caption that is the same in all its pieces and labels, at the same place of three pages.
- A caption without "Figure" under a drawing can be a part of the picture.

## The guard
`cleaning_growth` and `import_growth` have 44 layouts now; the new one draws charts, small pictures and signs that repeat on each page. `cell_borders` has its own test with 28 000 lines on a page.
Of the 14 new layout and PDF tests nine fail on `79b3fa1`; the others hold rules that must not change.

## Gates
All suites (1 233 tests), both guards, the long one of `cleaning_growth`, clippy `-D warnings` and fmt pass. Import of book G (text, cleaning, sentences, pictures), in turn with the code
before, four runs each, nothing else on the lock: at best 12.60 s before and 12.51 s now, 19.5 and 19.3 s of processor time. Cleaner version 20. Places and bookmarks of saved books move
with their sentences, as before.

## Open question: captions and "Read code & tables aloud"
With the switch on, captions are spoken too. `ReadAloud::includes` (`document.rs`) decides it, and `playable_in_order` and the page's `playbackOrder.ts` follow it. It is on purpose in our own
documents (design spec of 2026-10-21, "skipped by default", and `docs/android-logic/04-reader.md`), but the user's words are "captions are shown, not read". Not changed.

# Repeated pictures on full pages, and the memory for drawings (2026-12-24)
- **Cancel and the time limit** were looked at once for each picture that repeats. One small picture can come 200 times on each page of the document, so that one look could take many seconds. Now they are looked at for each place where it stands. And on a page with
  more than 3,000 lines nothing that repeats is compared any more: such a page is no page of text (the fullest one of the real books has 242 texts), and what repeats there counts as decoration.
- **Memory:** drawings that all stand at places of their own took 276 bytes each, and the estimate said 200. It says 300 now, so a PDF that doesn't fit is refused before it is cleaned.
- **Guards:** the new layout "one small picture as high as the text, again and again", three full pages of it, and a cleaning whose time ends in the middle of the comparison (`cleaning_growth`); a million drawings (`import_memory`). The last three fail on the old code.

# Round 16: the user's test on Windows

Branch `fix/round-11-cleaning`, on `3ab7247`. From the user's report on book G and the log beside it. The exports of that report are in `quality-of-life-core.md`.

## What changed
| Report | Status | Cause, and the rule now |
|---|---|---|
| One title of appendix B is two chapters, printed pp. 905 and 906 | fixed | The PDF has no outline, so the list is made of our headings. The title has three lines, and the page ends after the second one. Lines of a heading were only put together on one page. **A title at the foot of a full page goes on in the first line of the next page** when that has the same type and no number of its own (`Chapter 14`, `8`, `B.`), and when the title was not over: it goes on in lowercase, or its last line had no room for the next word. A title can be set narrower than the text, so its own longest line counts |
| The same, not in the report: PDF pp. 863/864 | fixed | The same cause |
| A sentence cut at PDF pp. 461/462; not in the report: 733/734 and 746/747 | fixed | The paragraph is set 18 points further in on both pages, but left and right pages have margins of different widths, so it seemed to start at another place. **How far a line stands in the text of its page counts now, too** |
| A sentence cut on PDF p. 515 | fixed | A note box that the end of a printed page cut in two; the halves stand three lines apart. **A line that ends on a comma ends no paragraph**: with nothing in between it goes on in lowercase up to four lines further down |
| PDF pp. 221, 489, 686, 728 and 888 | fixed in round 15 | Whole in the cleaned text of `3ab7247`. The user's version was of round 14 |

What depends on these rules:
- **An outline can name a cut title twice,** once for each part. The second entry pointed to the next page and stayed a chapter. It is left out when it is just the rest of the printed title (`toc.rs`).
- The heading of such a title now has all of the words that its outline entry has, so it takes its level from there.
- The chapters of an export and of the phone's list come from the same `toc`.
- "As far into the text" also holds for the items of a list that goes on over a page (`is_level`).
- `items_in_paragraph` takes a line right under the paragraph for proof that nothing stands between. A small table has room in four lines, so there the old two lines hold, and the table stays in its place (test).

## No harm done
Before (`3ab7247`) and after, by document: the seven books and 760 documents of the tester and of our own sets, with their chapter lists.
- **Only books C and G differ,** and nothing in the 760 others. In none is a word lost or added.
- Book G: pp. 461/462, 515, 733/734 and 746/747: a sentence is whole that was cut. Pp. 863/864 and 973/974: a title is whole, and the list has two entries less.
- Book C, p. 396: two of the six pieces of a quotation in double spacing are one (a comma at the end of a line). The rest of it is cut as before.

**No two real titles are one now.** All places where a title at the end of a page is followed by one of the same type on the next were listed first: four in the seven books, none in the sets. Two are the cut titles above. The other two
stay two: in book C a title of one word with room for more behind it, and in book D two posts whose titles stand at the top of their pages. Tests hold the same for titles with numbers of their own.

What stays wrong:
- A title whose line before the page end ends on a comma: that line is taken for text, because nothing on its page says that it goes on.
- What else starts in lowercase after a line without an end in book G is commands, their options and rows of tables.

## The guards and gates
Of the six new tests four fail on `3ab7247`. The one with a small table under a comma fails without the rule for blocks in such a gap, and the one with two real titles holds what must not change.

**The long guard found an old cost.** With the 45th layout on the feature branch the same seeds make other documents, and number 760 took 2.9 s of work, with the rules of this round and without them (the limit is 2.5 s). For each picture `figure_places`
compared every region at its height with every other one, and looked each up in the set of the boxes. Now the boxes are picked out once.

After both merges of `feature/quality-of-life`: 1,271 tests, both guards, the long one of `cleaning_growth`, clippy `-D warnings` and fmt pass, and the cleaned output of all documents is byte for byte what it was before the first merge. Cleaner version 21.
Places and bookmarks of saved books move with their sentences, as before.
