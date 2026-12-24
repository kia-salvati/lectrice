# Lectrice: PDF survey for the cleaner (2026-10-21)

Scope: look at five real PDFs (books A to E) and find the patterns the PDF cleaner must handle. This is research only. No app code was written. No PDF was changed.

Method: `pdfinfo` and `pdftotext` (plain and `-layout`), plus **pypdfium2** in a throwaway venv in the scratchpad. pypdfium2 uses the same PDFium engine as the Rust `pdfium-render` crate. For each character I read the unicode value, font name (`FPDFText_GetFontInfo`), font size (`FPDFText_GetFontSize`), char box, `IsGenerated` and `IsHyphen`. Then I grouped the characters into lines. I also ran whole-book stats (font/size histogram, first and last line of each page, odd characters, page labels, outline) on every page of every book. I looked closely at 6 to 12 pages per book.

Excerpts below are raw PDFium output. `y=` is the baseline in PDF points (0 = bottom of page), `x=` is the left edge, then font size and font name. Page numbers are **PDF page index (1-based)** unless I write "label".

Anything marked **UNVERIFIED** was not checked.

---

## 0. Engine facts that matter more than any one book (verified with pypdfium2)

1. **PDFium marks line-end hyphens.** If an ASCII `-` ends a line, PDFium gives the char unicode `0x0002` (`FPDFText_GetUnicode`). `FPDFText_GetText` turns it into `U+FFFE`, `FPDFText_IsHyphen` returns 1, and PDFium **removes the line break** after it. So the next line is glued on: `Unfortu￾nately`, `first￾choice`. PDFium does **not** know whether the hyphen is a real one (`first-choice`) or a syllable break (`Unfortu-nately`). The cleaner must decide. pdfium-render's char API probably exposes this as a `0x02`/`U+FFFE` char. **UNVERIFIED** in pdfium-render: the exact accessor names, and whether it exposes `is_hyphen`.
2. **The Unicode hyphen U+2010 (`‐`) is NOT marked.** The line break stays. Only book B uses it.
3. **Char order is not reading order.** book C: the footer page number comes 2nd, right after the running header and before the body. book B p23: the footnote comes before the body. book B p4: the ISBN at the bottom comes first. So headers, footers and footnotes must be found **by position**, never by "first line / last line".
4. **`FPDFText_GetFontSize` gives the nominal size, not the size you see.** Calibre (book A) reports body text as 20.0, but it looks like about 13pt (the line pitch is 17.3pt). The book B cover reports 1.0. **Only compare sizes inside one document** (ratios to the body size). Never use absolute thresholds.
5. **Generated spaces** (`IsGenerated=1`) have font size 1.0 and an empty box. Leave them out of every size statistic.
6. **Superscripts cause a line break.** PDFium puts `\r\n` before a raised, smaller run (book A p20, an exponent). Line building must merge runs that overlap vertically and sit next to each other horizontally.
7. **Leading spaces are dropped.** Code indentation exists only as the x offset (book C p69: `x=111.6` vs `x=155.3`). To show code in the view, rebuild the indent from `(x - block_left) / char_width`.
8. **Page labels and outline.** pypdfium2 `get_page_label` and `get_toc` work. `pdfinfo` does not show labels.

---

## 1. The five books

The notes on single pages stay local, since the books are copyrighted. In short:

| Book | Pages | Made with | What makes it special |
|---|---|---|---|
| **A** | 429 | calibre (an EPUB printed to PDF) | no headers, footers or page labels; headings in capitals, the outline in normal case; raised footnote marks, and one exponent that looks like one; "Click here to view code image" before listings; 48 pages without text |
| **B** | 164 | Antenna House | correct page labels; different footers on even and odd pages; syllable breaks with U+2010 (390, all at a line end), real hyphens as `-`; note boxes a bit smaller than the body; captions in body size; an index in two columns |
| **C** | 431 | pdfFactory (from HTML) | everything is Courier New, so a monospace font doesn't mean code: code is the *smaller* size (7.6 against 8.4); a running header on 430 pages; the page number looks like a heading; words that run together (about 275 places), citations with letters and years, page numbers in the prose |
| **D** | 368 | Google Docs | about 180 short posts: a heading, a large picture, text and bullets; no headers, footers or labels; an outline that is partly junk; Unicode "bold" and "italic" letters; emoji as bullets |
| **E** | 308 | XeTeX | page labels, a running header with chapter and page; code in 7.0 against a body of 10; footnotes that are mostly a URL; syllable breaks and real hyphens look the same; tables whose rows collapse into one line |

## 2. Cross-book pattern table

| Pattern | A | B | C | D | E |
|---|---|---|---|---|---|
| Producer | calibre (EPUB→PDF) | Antenna House | pdfFactory (HTML→PDF) | Google Docs | XeTeX |
| Running header | none | none | **every page**, y=742.5, fixed text | none | y≈602, "N: Chapter P" |
| Footer | none | y≈40.5, even/odd differ | page no. y≈63, 13.2 Bold | none | none |
| Printed page no. | none (`{xx}` leftovers) | in footer | in footer (= pdf index) | none | in header |
| Embedded page labels | no | **yes**, correct | no | no | **yes** (TOC pages empty) |
| Outline | good | good | good | partly junk | good |
| Body font / size | Times 20 (nominal) | Minion 10.5 | **Courier** 8.4 | Arial 14 | Crimson 10 |
| Code font / size vs body | Courier, smaller (17) | UbuntuMono, smaller (8.5) | **Courier, smaller (7.6), same font as body** | none | SourceCodePro, smaller (7.0) |
| Headings | bold, larger, ALL CAPS | Myriad, larger | Courier Bold larger | Arial Bold 21.3 | OpenSans Bold larger |
| Captions | 17 (smaller), "Figure 1.1" | **body size**, italic, "Figure 2-1." | "Table 1.1:" | none | 8.0 Bold, "Figure 8.2" |
| Footnotes | raised marker + "N. text" at 17 | 1 only, 8.0 | none | none | raised marker + "Ntext" at 8.0 |
| Citations | rare | none | **[ABC+77] style, 232** | none | none |
| URLs | in footnotes/front matter | some inline | none | none | 54, many in footnotes/code |
| Line-end hyphen type | `￾` = real | `‐` = break, `￾` = real | none | none | `￾` = **mixed** |
| Ligatures (ﬁ ﬂ) | none | none | none | none | none |
| Smart quotes | yes | yes | mostly straight `"` `'` | yes | yes |
| Multi-column body | no | no (index = 2 col) | no | no | no |
| Tables | rare | rare | some (grid of short lines) | none | several (rows collapsed) |
| Image-only pages | 48 | covers | none | 2 | 1 |
| Text defects | 1 lost letter (`stuf`) | none | **missing spaces** | NFKC-able styled letters, emoji | none |

**Ligatures:** none found in any book (0 of U+FB00–FB04). The ligature rule is cheap insurance only.
**Soft hyphen U+00AD:** none found.
**True two-column body text:** none. "Fix multi-column reading order" matters only for the book B index (which we skip anyway) and for tables.

---

## 3. Answers to the key questions

**Is "drop text below the median body size" safe? No.** It would delete:
- all code in book B, book C and book E (code is smaller than body in all three),
- book A block quotes, which are core content (an italic quote at the start of chapter 1, size 17 vs 20),
- book B note/tip boxes (9.6 vs 10.5),
- book E tables and the Terminology appendix (9.0 vs 10.0),
- captions in book A and book E (we may want these in the view).

It would **miss** book B captions (body size) and book C page numbers (larger than body). Size is a useful *signal* only when combined with position (bands at top/bottom), pattern (digits, `Figure N`) and font family.

**Code / terminal output policy (recommended):**
- **Detect** a block of 2+ consecutive lines where (a) the font is a monospace family that is *not* the body font (Courier, Mono, Code, Consol, Menlo; this is book-relative, so book C's Courier body is excluded) **or** (b) for a monospace-body book (book C), size < body by ≥ 5%, **plus** code-shape signals: lines start with `$ `/`# `, contain `{ } ; ( ) = :` or `<Snip>`, YAML `key: value`, or have deep x-indent. A single monospace line between body paragraphs (`$ lamp logs <name>`) is also a code block.
- **View:** show it as a code block (monospace, indent rebuilt from x).
- **Speech:** **skip**, and say a short cue once per block, for example "Code example." (or "Command." if the block starts with `$`). Reasons: (1) TTS reading `version: v1` or `{ lamp->draw(x0, y0); }` is noise and is slow to listen to. (2) The prose around the code nearly always explains it ("Run the following command…"). (3) The cue tells the listener to glance at the screen. Make "read code aloud" a per-book toggle (off by default).
- **Inline code** inside a body line (`lamp list`, `lamp.h`): keep it and speak it as normal text.

**Recommended keep/skip table:**

| Element | View | Speech | Notes |
|---|---|---|---|
| Body paragraphs | show | speak | |
| Chapter/section headings | show | speak | Use outline titles for casing when they match (book A ALL CAPS). |
| Bullet / numbered lists | show | speak | Strip the bullet glyph (`• · ● 🔹 ▶️`), keep "1." numbers. |
| Block quotes (book A) | show | speak | |
| Notes/tips/warnings (book B 9.6 box, book E `Note:`) | show (styled) | speak | Maybe prefix "Note." |
| Code blocks, terminal output | show | **skip + cue** | |
| Figure/table captions | show | **skip** (v1) | Option: speak "Figure 2-1: The generic lamp". Open question. |
| Tables | show (as lines/grid) | **skip + cue** "Table." | Row text collapses badly in book E. |
| Images | (render page crop later) | skip | No text layer. pictures with text in book D lose their content (OCR = later). |
| Running headers/footers, page numbers | hide | skip | Turn into metadata: page label. |
| Footnote markers | hide (or superscript link) | skip | Only when a matching footnote exists on the page. |
| Footnote bodies | show collapsed at block end | skip | |
| Citations `[12]`, `[ABC+77]` | show | skip | |
| URLs | show | skip | Maybe say "link" when the URL is the whole sentence object. |
| "Click here to view code image" (book A) | hide | skip | |
| TOC pages | hide (we have the outline) | skip | |
| Index | hide | skip | |
| Bibliography (book C p416+) | show (or hide) | skip | |
| Copyright / title / "Tweet this book" / ads (book D p2) | show | skip | |
| Cover / image-only pages | placeholder | skip | |

---

## 4. Proposed v1 cleaning pipeline

Input: `TextRun { pdf_page, text, font_name, font_size, bbox }` from PDFium, in PDFium char order. Rules run in order. Each rule tags runs, lines or blocks as `Speak`, `ShowOnly` (in the view, not spoken), or `Drop` (not even shown). Confidence: **H** = seen and checked on several books, **M** = works on the samples but has edge cases, **L** = a guess.

| # | Rule | What it detects / does | Decision | Conf. | Books |
|---|---|---|---|---|---|
| 1 | **Document profile** | Over the whole document (ignoring generated chars and size < 2): body size = the most common (font, size) by char count. Body font family. `mono_body = body font is monospace`. Heading sizes = sizes ≥ 1.15× body seen on short lines. Keep everything as ratios. | n/a | H | all |
| 2 | **Page labels** | `label = pdf.page_label(i)`. If it is empty or missing, fall back to the number found by rule 4. Store `pdf_page` + `label` (only when label ≠ pdf_page) as block metadata. | metadata | H | book B, book E (embedded); book C (from footer) |
| 3 | **Build lines** | Merge runs with overlapping vertical extent and small x gaps, **including** raised smaller runs (superscripts), even if PDFium put `\r\n` between them. Trim trailing spaces (book C). Keep PDFium order between lines, *except* that rules 4/5/8 pull out position bands first. | n/a | H | all |
| 4 | **Header/footer bands** | For each page, take lines in the top 12% and bottom 10% of the page height. Normalize digits and roman numerals to `#`. A band line is a running header/footer if its normalized text (or its "page-number-only" shape `^\s*[#ivxlc]+\s*$`, `# \| …`, `… \| #`, `#: … #`) repeats on ≥ 30% of pages in that band (compare odd and even pages separately). Pull the number out as the printed label. | **Drop** (text), label → metadata | H | book C, book B, book E |
| 5 | **Lone page numbers** | A band line that is only a number/roman numeral, ±1 of the expected label (chapter-start pages in book B: `'1'` at y=42.8). | Drop → metadata | H | book B, book C |
| 6 | **Image-only / empty pages** | Fewer than ~5 real chars. | placeholder in view | H | book A (48), book D, covers |
| 7 | **Page classifiers** (whole page) | **TOC:** ≥ 40% of lines end with `\.{3,}\s*\d+$`, `(\. ){3,}\d+$` or a trailing number, *or* the page lies between outline items titled "Contents"/"Table of Contents" and the next item. **Index:** heading "Index" plus many lines matching `, \d+(–\d+)?` / `see also`. **Bibliography:** heading "Bibliography/References" plus `^\[[A-Za-z+]+\d+\]` lines. **Copyright:** contains `ISBN` / `All rights reserved` / `Copyright ©`. Prefer outline titles to find these sections. | TOC, Index: Drop. Bibliography, copyright, book A "Code Snippets" pages: ShowOnly | M | all |
| 8 | **Footnotes** | (a) Bottom-of-page lines with size ≤ 0.85× body, starting with `^\d{1,3}` (`1. And then…`, `1https://…`, `1 A lamp…`), placed below the last body line (*position*, not char order). (b) Markers: a raised (baseline +≥ 20% of size), smaller (≤ 0.8×) run of 1–3 digits at the end of or after a word. **Drop a marker only if a footnote with the same number is on that page**, otherwise keep it as a superscript (book A `10^22`). | footnote body: ShowOnly (attach to the block). Marker: hidden in speech | M | book A, book E, book B |
| 9 | **Code blocks** | See §3. 1+ consecutive lines in a non-body monospace font, or (if `mono_body`) a smaller monospace size with code-shape signals. Rebuild indent from x. | ShowOnly + spoken cue | H for book A/book B/book E, M for book C | all but book D |
| 10 | **Known junk lines** | `^Click here to view code image$`. `\{[xivlc]+\}` leftovers. | Drop | H | book A |
| 11 | **Headings** | A short line (< ~12 words, no final period) with size ≥ 1.15× body, or a bold-family font ≠ body on its own line with space above. Merge stacked heading lines (book B `CHAPTER 1` + `Introduction`, book A `1` + the title) into one. Match against outline titles (fuzzy, case-insensitive). If they match, use the outline's casing and level. | Speak, block type = heading | M (H when outline-matched) | all |
| 12 | **Captions** | `^(Figure\|Table\|Listing\|Example)\s+\d+([.\-]\d+)*[.:]?\s` as a line on its own (any size). | ShowOnly (v1) | H | book A, book B, book C, book E |
| 13 | **Tables** | 3+ consecutive lines at smaller-or-body size where lines start at 2+ repeated x columns (book E x=59.5/216, book C Table 1.1) or have a bold first row, often between a caption and body. | ShowOnly + cue "Table." | L | book C, book E |
| 14 | **Note boxes** | Lines indented ≥ 40pt more than body with size 0.85–1.0× body (book B), or lines starting `Note:`/`Tip:`/`Warning.` | Speak (type = note) | M | book B, book E |
| 15 | **Lists** | Line starts with `[•·●▪◦🔹▶️➤✔-]\s` or `\d+\.\s` (and is not a footnote). Strip the glyph for speech. Continuation lines are indented to the text start. | Speak | H | all |
| 16 | **Paragraph building** | Join lines into paragraphs: break on y-gap > 1.4× line pitch, on an indent change, or when a line ends with `.?!:` and the next starts at the left margin. Join across page breaks when the last block of page N has no final punctuation and the first body block of N+1 starts lowercase (the block keeps `pdf_page` = start page and records `continues_on`). | n/a | M | all |
| 17 | **De-hyphenation** | (a) `U+2010` at line end: join, remove the hyphen. (b) `￾`/`0x02` (PDFium marker) or ASCII `-` at line end: build a book vocabulary from all words that appear *unbroken* mid-line. If `left+right` is in the vocab (or in a dictionary) and `left-right` is not seen with a hyphen mid-line, join without the hyphen (`unfortunately`, `windows`, `containers`). Otherwise keep the `-` (`first-choice`, `lamp-post`). Default when unsure: **keep the hyphen** (a TTS reads "first-choice" fine, but a wrong join like "firstchoice" is worse). | text fix | H for book B, M for book E | book B, book E, book A |
| 18 | **Unicode normalize** | NFKC (turns `𝐦𝐞𝐫𝐠𝐞` into `merge` and `ﬁ` into `fi`). Drop U+FE0F, U+200B, and `￾` leftovers. Map `∼` to `~`. Keep smart quotes in the view. Speech may map them to ASCII. | text fix | H | book D (styled letters), book E |
| 19 | **Speech-only filters** (inside Speak text) | Citations: `\[(\d+([,–-]\d+)*\|[A-Z][A-Za-z+]*\d{2}[a-z]?(,\s*[A-Z][A-Za-z+]*\d{2})*)\]`. URLs: `https?://\S+`, `www\.\S+`, and bare `domain.tld/path` (`example.com/register`, `example.org`). Emails. Emoji (`\p{Extended_Pictographic}`). Keep the view text as it is. | skip-speech spans | H for `[..]`/URL, M for bare domains | book C, book A, book E, book D |
| 20 | **Page cross-refs** (optional) | `\((page )?\d{2,3}\)` after a pattern name (book C `Name (page 366)`). | skip-speech | L | book C |

Not in v1: splitting book C's joined words (`theLampShade`), OCR for images (pictures with text in book D), and table structure.

---

## 5. Test fixture list

35 cases on pages of the five books: 1–8 book E, 9–15 book B, 16–21 book C, 22–30 book A, 31–35 book D. The fixtures and the text
they look for stay local (`backend/README.md`). `backend/crates/lectrice-domain/tests/cleaning_invented.rs` holds the same cases on
invented pages with the same layouts.

## 6. Risks and open questions for the user

1. **Captions:** speak them ("Figure 2-1: The generic lamp") or skip? I recommend skipping in v1, because the figure itself can't be heard.
2. **Code cue:** is "Code example." OK, or would you rather have silence or a short tone? Should there be a per-book "read code" toggle?
3. **Tables:** skip with a "Table." cue (recommended), or try to read rows? book E rows collapse into one line.
4. **Exponents** like book A `10^22`: say "10 to the 22"? Rare (1 case found).
5. **book C missing spaces** (`theLampShade`, `Forexample`): accept them in v1, or add a careful dictionary split later? A split could break real identifiers like `aLamp`.
6. **Bibliography/copyright:** hide completely, or keep visible but silent? I proposed visible but silent.
7. **The pictures of book D** carry most of its content, but they have no text layer. OCR would be a separate feature.
8. **book A page labels:** book A has no printed page numbers, so only `pdf_page` exists. The book A index refers to print pages that are not in this PDF.
9. **Font size is nominal** (book A 20 for about 13pt text). All rules must use ratios to the body size. **UNVERIFIED:** whether pdfium-render's `scaled_font_size()` gives the effective size. If it does, use that.
10. **UNVERIFIED:** pdfium-render's char API for the `0x02`/`U+FFFE` hyphen marker and `IsHyphen`. Check this with a small Rust test on book E p9 before building rule 17.
11. **Risk: header detection on short documents** (< 10 pages) has too few repeats to work. Fall back to "band + digits-only" rules.
12. **Risk: footnote vs. numbered list** (book A has both). Tell them apart by size (17 vs 20) and position (below the last body line). Fixture 22 plus book A p39 should cover it.
13. **Not verified here:** a true two-column body layout. None of these books has one, so the "fix multi-column order" rule cannot be tested with this set. A two-column paper should be added to the fixtures later.
