# QA round 3: build brief for the UI parts (2026-12-20)

**For:** the Fable agent that writes the components. **Written by:** Opus. Don't research, add options or decide UX. The
data side is done: use the names below as they are. If something can't work, stop and say so. Reuse the existing tokens,
components and spacing only: no new colours, no new dependency. Match the code around you; comments only for intent that
isn't obvious.

## Part A: the page (`frontend/src/` of this repo)

### A1. Opening an older book
`useDocument` now returns `isUpdating`. In `pages/ReaderPage/ReaderPage.tsx`, the loading state becomes its own small
component in that folder, `OpeningDocument.tsx`, props `{ isUpdating: boolean }`:
- `false`: exactly what is shown today (`Opening document…`).
- `true`: in the same `centered` layout, a `centered.title` heading "Updating this book…", a `centered.text` paragraph
  "This version of Lectrice cleans PDFs better, so it goes through the book once more. It can take up to a minute. Your
  reading place is kept.", and an indeterminate native `<progress>` like the one in `DropZone` (60 % wide, centred,
  `aria-label` "Updating this book"). The paragraph is at most 28rem wide.
- Screen readers hear the change once: one `role="status"` region that stays mounted in both cases.

### A2. Numbered list items
`hasOwnMarker(text)` (`utils/listItems.ts`). In `ReadingView/BlockView.tsx`, a `listItem` whose first sentence's text has its
own marker gets a class `numberedItem` instead of `listItem`: the same margins, no "•", and a hanging indent, so the number
stands at the left edge where the bullet of other items is and wrapped lines align with the text of bulleted items
(`padding-left: 1.25em; text-indent: -1.1em`, and no inherited `text-indent` on the page marker inside).

## Part B: the phone (the `lectrice-android` repo, Kotlin + Compose)

### B1. Import a voice model on the model page
`ModelPageScreen` (`feature/settings/.../ModelScreens.kt`) gets a parameter `onImportFile: () -> Unit` (after `actions`).
Under the last card, centred, the same control `ChooseModelScreen` has: `LectriceTextButton(R.string.choose_import)` with the
`Spinner()` as `leading` while `state.importing`. In **both** screens `enabled = state.canImport`. While `state.importing`, a
line under it (`bodyS`, `fg2`, centred, polite live region): new string `choose_importing` "Checking and installing the
file…". Both screens; in `ChooseModelScreen` make sure the longer bottom stack hides no card.

### B2. An older book
`RecleaningView` (`feature/reader/.../ReaderScreen.kt`): under "Updating this book's text…" a second line, `bodyS`, `fg2`,
centred text, new string `reader_recleaning_why`: "This version of Lectrice cleans PDFs better, so it goes through the book
once more. It can take up to a minute. Your reading place is kept." Then the progress line as today. Both texts are one polite
live region.

### B3. Numbered list items
`ListItems.hasOwnMarker(text)` (`core:model`). In `ReaderText.kt`, a `ListItem` whose first sentence has its own marker draws
no `BULLET`; the number stands at `LIST_BULLET_OFFSET` and wrapped lines align with `LIST_INDENT` (a `TextIndent` in the style;
the highlight is drawn from the layout, so it follows).

### B4. Removing a book that has an exported audiobook
- Library `RemoveDialog`: the checkbox shows when `exportCount > 0` (the numbers are real now). Under its label, a note in
  `bodyS`, `fg2`, aligned with the label's text: new strings `remove_exports_stay_one` "Otherwise it stays in Lectrice, under
  Settings → Storage." and `remove_exports_stay_many` "Otherwise they stay in Lectrice, under Settings → Storage." Give
  `CheckboxRow` (`core:designsystem`) an optional `note: String? = null`, inside the same toggle target; other callers don't
  change.
- Storage screen's remove dialog (`StorageScreen.kt`): `book.exportCount` (a `StorageBookRow` field). When it is above 0, an
  extra paragraph like the other `extra` lines in `RemoveDialog`: new strings `storage_remove_exports_stay_one` "Its exported
  audiobook stays. You can delete it below, under Exports." and `storage_remove_exports_stay_many` "Its exported audiobooks
  stay. You can delete them below, under Exports." (Use the section's real name if it isn't "Exports".)

200 % font and 360 dp width must work everywhere.

## Check before you hand back
Part A, from `frontend/`: `npx tsc -b`, `npm run lint`, `npm test`. Part B: don't run Gradle (the caller does). Don't commit
and don't touch other files.
