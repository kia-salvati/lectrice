# Footnotes: build brief for the UI parts (2026-12-20)

**For:** the Fable agent that writes the components. **Written by:** Opus. Don't research, add options or decide UX. The data side
is done: use the names below as they are. If something can't work, stop and say so. Reuse the existing tokens, components and
spacing only: no new colours, no new dependency. Match the code around you; comments only for intent that isn't obvious.

A footnote is now a block of its own kind, right after the paragraph that carries its mark. Its first sentence starts with the mark as
raised characters and a space (`¹ The lamp…`, `* The lamp…`); the same raised mark stands in the paragraph. Both are ordinary text, so
the marks need no work: they are small already. A new setting says whether footnotes are read aloud; off at first.

## Part A: the page (`frontend/src/` of this repo)
Types: `FootnoteBlock` (`kind: 'footnote'`), `ReadAloud { skippedBlocks, footnotes }` (`types/document.ts`).

- **A1 Switches.** `PlayerPopover` takes `readAloud: ReadAloud` and `onReadAloudChange: (next: ReadAloud) => void` instead of
  `readSkipped` / `onReadSkippedChange`. Replace `ReadSkippedSwitch` by a folder `ReadAloudSwitches` that shows two rows with the markup
  of today's one: "Read code & tables aloud", then "Read footnotes aloud". Same spacing as between the other rows of that section.
- **A2 The note.** In `ReadingView/BlockView.tsx` a `footnote` is a `<p>` with a new class `footnote` in `ReadingView.module.css`, its
  sentences drawn like those of any text block (tap, highlight, page markers). Look: `font: .8125em/1.55 var(--serif)`, colour
  `var(--fg2)`, indented `1.25em` on the left, margin `-.35em 0 1em` so it sits with the paragraph above. No box, no line, no
  background: the boxed `note` stays as it is. A note that is being read takes the highlight's own colours. `role="note"`.
- **A3 Wiring.** `ReadingView` and `BlockView` get `readAloud: ReadAloud`; `SkippedBlockView` keeps its `readSkipped` boolean
  (`readAloud.skippedBlocks`). While footnotes are off, a tap on a note goes through the same click handler as any sentence: playback
  resolves it to the next sentence that is read. Don't disable it.
- **A4 Mock data.** In `api/mock/sampleText.ts` add a raised mark to one sentence of the paragraph before the existing `note` on page 17
  and a footnote block after that paragraph, with `speechText` without the mark. Invented text only.

## Part B: the phone (the Android repository, Kotlin + Compose)
`BlockKind.Footnote`, `ReadAloud(skippedBlocks, footnotes)` (`core:model`); `setReadFootnotes(Boolean)` exists in the reader, export
and settings actions; the current value is `readAloud.footnotes` beside each `readAloud.skippedBlocks`.

- **B1 Switches.** Directly under each "Read code & tables aloud" row, the same row again for "Read footnotes aloud": player sheet
  (`PlayerSheet.kt`, also the disabled state and subtitle while an audiobook file plays), export page (`ExportPage.kt`), settings
  (`SettingsScreen.kt`). Strings `sheet_read_footnotes` and `settings_read_footnotes`: "Read footnotes aloud". Icon: `LectriceIcons.Notes`
  if there is one, else the icon the text blocks use; no new icon file.
- **B2 The note.** In `ReaderText.kt` a `Footnote` is drawn by `TextBlock` with a new style `footnote` in `ReaderStyles`: serif, 0.82 of the
  paragraph's size and line height (rounded up to 12 sp at least), colour `c.fg2`, start padding `LIST_INDENT`, bottom padding
  `PARAGRAPH_GAP`, top padding 0. The highlight works as in other text.
- **B3 Listen view.** `CurrentSlot`: a footnote looks like a normal sentence. Nothing else changes.

200 % font and 360 dp width must work everywhere.

## Check before you hand back
Part A, from `frontend/`: `npx tsc -b`, `npm run lint`, `npm test`. Then `npm run dev:mock` on a free port and Chrome headless: look at page 17
in light and dark, and at the popover with both switches; stop the server you started. Part B: don't run Gradle (the caller does). Don't
commit, and don't touch `backend/`, `rust/` or anything outside the files these parts name.
