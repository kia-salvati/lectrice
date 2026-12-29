# Lectrice: a player on every screen, a comfortable page and natural pauses, spec (2026-12-25)

Status: **ready to build, nothing is built.** For core and page 0.6.0, desktop 0.4.0, Android 0.3.0. The screens are the options marked A in
`design/2026-12-25-next-version-options.html`, parts 1.4, 3 and 4, with one change: the button on another book names that book ("Listen to …").
Steps, files and tests: `docs/2026-12-25-player-page-pauses-plan.md`. It continues `docs/2026-12-23-quality-of-life-spec.md` ("QoL") and
`docs/2026-12-24-reader-buttons-and-notes-spec.md` ("Notes"), and changes QoL §3, §7 and §8.

Code read on 2026-12-25: core and page `caff4ef` (0.5.1), desktop `662822d` (0.3.1), Android `5cb0aa8` (0.2.0). Marks: **(measured)** tried today, **(read)** seen in the
code and not run, **(target)** a number to reach, **(to check)** not known yet.

Short paths: `page/` = `lectrice/frontend/src/`, `core/` = `lectrice/backend/crates/`, `desktop/` = `lectrice-desktop/`. Kotlin files are named without their folders.

## 0. What is in it, and what the code does today

| Part | Today | Where |
|---|---|---|
| Reading in the library | The player lives in the reader's screen. When that goes, the sound element is emptied. | `page/App.tsx:22-24`, `page/pages/ReaderPage/ReaderScreen.tsx:80`, `page/hooks/useAudioElement.ts:47-50` (read) |
| Another voice model (desktop) | The engine is part of the reader's `key`, so the reader is built anew and stands paused. | `page/desktop/DesktopApp.tsx:206` (read) |
| A PDF from the file manager (desktop) | One file alone leads to the library, which stops the voice. Several, or one more during an import, leave the book open. | `page/desktop/DesktopApp.tsx:132-156` (read) |
| Another book (phone) | Every opened book is loaded into the player: pause, list emptied, sleep timer off. | `ReaderViewModel.kt:151`, `Media3PlaybackController.kt:159-167` (read) |
| Adding a PDF (phone) | The new book opens by itself, and so stops the voice. | `LibraryViewModel.kt:274-280` (read) |
| Column width (phone) | The limit of 640 dp has no effect. | `ReaderText.kt:180` (read), §2.7 |
| Pauses | sherpa-onnx cuts quiet parts to a fifth, also commas. | `core/lectrice-infra/src/speech/kokoro.rs:168` (measured), §3.1 |
| The voice (desktop) | It runs inside the app. sherpa-onnx ends the whole program when something is wrong. | `desktop/src-tauri/src/composition/mod.rs:420-429` (read), §5 |
| Release files | Linux on GitHub; Windows cross-built on a Linux computer; Android built and signed on one computer. | `desktop/.github/workflows/linux-release.yml`, `desktop/scripts/build-windows.sh` |

**Not in this version:** a list of own words, a mark on the word that is spoken, starting from a word, the graphics card, margin notes beside their paragraph. §7 says what this
version prepares for them.

## 1. Reading never stops

**Rule: only the listener, the sleep timer or the end of the book stops the voice.** One exception by choice: writing a note (it waits, then goes on). What the outside world does (a phone call, a
headset pulled out, no loudspeaker) still pauses it; the table says how.

### 1.1 Two words
- **Heard book:** the one the player holds, playing or paused. There is at most one. Place, sleep timer, media keys, lock screen, read-ahead, computer helper and jump history belong to it.
- **Shown book:** the one on the screen. Text, bookmarks, notes, search, chapters, page viewer and text look belong to it.

They are the same book most of the time. Every place in the code that is keyed by a document must say which of the two it means.

### 1.2 Every case

"Goes on" = not even a short gap, and the sleep timer, speed and place are untouched. Both apps, unless a column says otherwise.

| What happens | The voice | Else |
|---|---|---|
| Library, storage, licences, model page, computer helper (phone) | goes on | the small player is there (§1.6) |
| Settings (desktop: a dialog) | goes on | the small player works inside the dialog |
| Chapters, find, page viewer, figure viewer | goes on | |
| Questions ("Remove this book?"), file dialogs | goes on | the player can't be pressed while a question is open; media keys work |
| First-run or voice screen (desktop) | goes on | the small player is there |
| Another book is opened to look | goes on | §1.7 |
| A PDF is added, from anywhere, one or many | goes on | nothing opens by itself; "… was added · Open" (§1.9) |
| A PDF from the file manager or "Open with" | goes on | as above. Phone: its question first, as today |
| Another voice | goes on | the sentence that is heard ends in the old voice; at most two more that are ready may still be in it |
| Another voice model | goes on after a gap of the loading time | the sentence that is heard and the ones that are ready are still heard, then "Preparing audio…", then the new voice at the next sentence. A switch that fails goes on with the old model, which is loaded again |
| A voice model is downloaded, imported, deleted | goes on | the model in use can't be deleted, as today |
| Speed, pauses, text look, "read aloud" switches | goes on | pauses count from the sentence after next at the latest |
| A voice sample | the book waits, then goes on | one voice at a time. Also when the sample fails, another is started, or the screen is left |
| Writing a note, in either book | waits, then goes on | rules of Notes §4.3 and `note-resume.json`, unchanged |
| A backup is saved | goes on | |
| A backup is restored | goes on | the heard **and** the shown book keep their place; settings of the backup apply at once |
| An export starts, runs, ends, fails | goes on | listening is made first, as today |
| The computer makes speech for a phone (desktop) | goes on | own listening first, as today |
| The computer helper is lost (phone) | goes on | the phone's own voice takes over, as today |
| The heard book is renamed | goes on | player, lock screen and media display show the new name |
| The heard book's PDF is added again | goes on | "already in the library", as today |
| The heard book's text is replaced (repair of a damaged book) | goes on at the same place | the player reads the book again and takes the place the core moved |
| The heard book is removed | stops after the question, which says so | Undo brings the book back, not the voice |
| Another book is removed | goes on | |
| Sleep timer | ends the sentence with a fade, pauses | §1.4 |
| End of the book | stops | "Finished", nothing starts by itself (§1.6) |
| Playing from an audiobook file (phone) | all rows above hold the same | the file is gone: stops with today's banner, and the small player says it on other screens |
| Phone call | pauses, goes on after it, as today | a long one steps back (QoL §9) |
| Another app takes the sound for good, headset pulled out | pauses, as today | |
| Phone locked, app swiped away while playing | goes on, as today | |
| App swiped away while paused | everything ends, as today | |
| Desktop window closed | the app ends, so the voice does | place saved, as today; no tray icon in this version |
| The page's process ends by itself (desktop on Linux) | stops; the page comes back with the same heard and shown book, and the reading goes on by itself after about 2 s, from the start of the same sentence (user, 2026-12-29) | §1.10 |
| The computer sleeps | stops with it; awake while plugged in, as today | |
| No loudspeaker, sound output fails | pauses, says so, "Try again" | |
| A sentence can't be made | §1.5 | |

### 1.3 Which book is heard

| The heard book is | You open book X to look | You press "Listen to X", ▶ at X in the library, or a sentence in X |
|---|---|---|
| none | X is heard, paused at its place (as today) | X plays |
| playing, preparing, or waiting for a note or a sample | X is only shown | X takes over and plays; "… waits at p. 265 · Go back to it" |
| paused or finished | X is heard, paused | X plays; the same message if it had been played in this session |

- A sentence pressed **in the heard book** does what it does today: the place moves, playing or paused stays as it was.
- Taking over: save the old place, stop the old read-ahead, load the new one. "Go back to it" is there for 10 seconds, waits while it is pointed at or focused, and plays the old book again if it had played.
- A book that is only shown never saves a place and never changes `listenedAt`. It counts as opened, so it moves up in the library.

Cases: `shared-cases/heard-book.json`, run by the page and the phone.

### 1.4 Place, sleep timer, media keys
- **Place:** saved as today (each new sentence, at most twice a second, and on pause), also at taking over, before a removal, and when the window closes. The saver belongs to the player, not to a screen.
- **Sleep timer:** belongs to the player. It counts sound only and survives screens, another shown book and taking over. "End of chapter" then means the new book's chapter; without chapters the timer goes off and
  a message says so. This replaces "a book change cancels it" (QoL §7). Removing the heard book turns it off.
- **Media keys and lock screen:** always the heard book, on every screen. Desktop shows book, chapter, "Lectrice" (`page/hooks/useMediaSession.ts:38` sets the title only). Phone: "previous" goes back one
  sentence; today it restarts the current one, because `Media3PlaybackController.kt:149` allows no jump to the one before and `PlaybackService.kt:32-47` doesn't change the command.
- **Step back after a long pause:** unchanged, and also from the small player on other screens.

### 1.5 When something goes wrong
The phone has a rule (`PlaybackErrorPolicy.kt`), the desktop pauses at the first failure (`page/hooks/usePlayback.ts:137-145`). Both now follow the phone's:

| Failure | Does |
|---|---|
| One sentence can't be made or played | one more try; then it is left out, and a message says "One sentence couldn't be read. It was left out." |
| The third sentence in a row | stop, with the banner and "Try again" |
| The voice doesn't work at all | stop (§5.4) |
| The sentence isn't in the book any more | read the book again, go on at the moved place |
| The voice isn't in the model | go on in the default voice |
| Sound output | pause, banner, "Try again" (no skipping: the next one would fail, too) |

On a screen without the book, the small player says "The voice stopped" and a press on it leads to the book and its banner. Cases: `shared-cases/audio-errors.json`.

### 1.6 The small player
**Desktop, other screens:** the pill of the reader at the same place, with previous, play or pause, next, and the book's name with "p. 265". The sleep timer's moon stays. No ⋯: that panel belongs to the book.
**Phone, other screens:** the same, at the bottom, left of the round "Open PDF" button, which keeps its place (the pill ends 84 dp from the right edge). Shown in library, settings, storage, licences, model page, download and computer helper.

- It shows while a book plays, and while one is paused that was played since the app started. A book that was only opened doesn't bring it. No ✕: it goes when another book takes over or the book is removed.
- **A press on the name** leads to the heard book with its sentence in view, also when the reader had scrolled away.
- Words: "The Long Book · p. 265"; "Paused · The Long Book"; "Preparing audio…"; "Finished · The Long Book"; "The voice stopped". Only the name shrinks.
- **Finished:** "Start again" and "Library" take the place of the three buttons (in the library only "Start again"). Nothing starts by itself.
- **Room:** lists, dialogs and pages get free space at their end, as high as the pill plus 24 px, so nothing stays covered. Messages stand above it.
- **Phone library:** while the pill shows, the card "Continue listening" goes and the heard book is the first row, with the moving bars. This also ends today's fault that the card shows the book opened last (`LibraryViewModel.kt:152`), not the one that is read.
- **Desktop settings:** a modal dialog makes everything outside it dead for mouse and keyboard, so the pill is drawn **inside** the dialog while that is open. Only the settings do this; short questions don't.
- **Keys on other screens (desktop):** Space plays and pauses, outside fields, buttons, links and open questions. The other reading keys work only in the heard book. In a book that is only shown, Space is the heard book's; C, Ctrl F and
  the text size work on the shown one; B says "Nothing is read in this book".
- **Screen readers:** a group "Player"; the name is a button "Back to The Long Book, page 265". Only changes of state are announced, never each page.

### 1.7 Another book
- The page opens at the book's own place, without a yellow sentence: that would say it is being read. Saved bookmark signs are there and work.
- **The button "Listen to {title}"** stands above the pill, main colour. Phone: beside it a round button "Chapters and find" of the shown book, since the pill has no ⋯ there.
- Making an audiobook from a shown book: desktop, the book's menu in the library gets "Make an audiobook…", a dialog with today's export panel. "Open book" on an export's message opens that dialog when another book is heard. Phone: the book sheet of the library gets the same line.

**Long titles**, also in the pill and in "… waits at p. 265". One rule, `shortTitle(title, max)`, max 40 characters on the computer and 28 on the phone, counted in code points:

| Step | Title | Shown (max 28) |
|---|---|---|
| 1. It fits | Quarterly Notes | Quarterly Notes |
| 2. The part before ":", " - ", "–", "—" or "(", if it has 8 characters or more and fits | Calm Software: How to Build Things That Do Not Shout | Calm Software |
| 3. Whole words and "…" | A Field Guide to the Quiet Streets of Northern Towns | A Field Guide to the Quiet… |
| 4. One long word | cut inside it, never between a letter and its accent | |

- CSS or Compose may still shorten the result in a very narrow window, only the title and never "Listen to".
- **Screen readers and the tooltip get the whole title,** up to 200 characters (the limit of book names). The visible words are its beginning, so speech control can say what it sees.
- The title stands isolated (`<bdi>`, Compose bidi isolation), so one in another writing direction doesn't turn the button around. No title: the file's name, as everywhere.
- Cases: `shared-cases/short-title.json`.

### 1.8 Find while it reads
- **A press on a place found only shows it.** The voice stays where it is, playing or paused. A press on a sentence listens from there. The round sign in the player leads back. This takes "search result" out of the list of jumps (QoL §3); chapters, bookmarks and the slider still
  move the voice. In a book that is only shown they move the view.
- Desktop: "2 of 12" and two arrows; Enter next, Shift + Enter the one before; it starts at the first place after the text in view and goes round at the end. More pages of results are loaded when needed. Phone: a press on a line shows it, as on the desktop; no arrows.
- The words stay when the list closes, until they are cleared or the book is left. "Chapters" or C opens the list with an empty field, as today (`page/pages/ReaderPage/ReaderScreen.tsx:89`); Ctrl F brings the words back, selected.
- Words are underlined in the text only while the list is open, as today.
- Desktop library: Ctrl F leads to "Find a book" above the list. It compares names and file names like the book search does. The words go in the body of a `POST`, because addresses stand in the log.

### 1.9 Messages
"{file} was added · Open", 8 seconds, held while pointed at or focused, in the place where cards stand today. Several: "5 PDFs were added", without "Open". A PDF that fails says so as today. When **nothing plays at the moment the import ends**, a single book opens by itself as today.
While a PDF is dragged over any screen of the desktop: "Drop to add it to the library", and in a book "This book stays open".

### 1.10 After an end of the page's process (desktop)
The web view draws the page in a process of its own. When that ends by itself, the shell loads the page again (`page_recovery.rs`). If the book was being read, the reading goes on without Play.

- **Paused as before, with Play, when** it was paused or finished; when a note was being written or a voice sample was heard; when the sleep timer had ended or its last sentence was fading; when no voice can run (it says so and loads none by itself); when the page was loaded again on purpose; after a new start of the app.
  Also when more than 2 minutes have passed since the page was last heard of: a computer that slept, or a page that hung.
- **Somebody does something first:** whoever opens or starts another book before the reading goes on is not interrupted. A note that is begun in that moment comes first, and the reading goes on after it.
- **The sleep timer runs on** with the time that was left, also when the reading waits for Play. The sentence that is heard again may count twice. Speed, voice and volume are settings and stay.
- **Twice in a row, not more.** If it is the reading that ends the page, the third time it comes back paused, because the shell gives the page up after three times. Five minutes without going on by itself begin the count anew, as in the shell.
- **A web view that wants a press before any sound:** paused, without an error, and Play works.
- **In a browser** the page stays paused, as before: a doubled tab or one that is brought back days later has the same signs as one whose process ended.
- On Windows the web view shows a page of its own and somebody loads ours again; then the same rules hold. Not seen on a Windows PC.

## 2. The comfortable page

**Who changes nothing sees today's page,** letter for letter. Exceptions, on purpose: the phone's column on wide screens (§2.7).

### 2.1 Where
Computer: "Aa" in the strip, left of the gear. Phone: ⋯ → "The page", a sheet that leaves the text visible above it. Both also in Settings → Reading. A press shows at once in the book.

1. **Three ready pages:** Usual, Airy, Clear letters. They set letters, lines, spacing and width, never size, paper or quiet.
2. Text size, A− and A+, in percent.
3. Paper.
4. "Change one thing": the four single settings. None of the ready pages is marked when they fit none.
5. "Quiet the other paragraphs", off at first.
6. Phone: "Keep the screen on", off at first.

### 2.2 The values

| Setting | Values (first = usual) |
|---|---|
| Letters | Usual (today's serif), Clear (Atkinson Hyperlegible), Dyslexic (OpenDyslexic, shown at 88 % and with 1.15 × the line height, as it is wide) |
| Lines | 1.7, 1.95, 2.2 of the letter size (phone: usual stays its 1.68) |
| Spacing, letters / words | 0 / 0, 0.03 / 0.1, 0.06 / 0.2 em |
| Width, computer | 32, 26, 40 em |
| Width, phone | side margin 16, 28, 8 dp; at most 640, 520, 800 dp of text |
| Text size | 15, 17, **19**, 22, 26, 32, 38. The phone gets the last two |
| Paper | System, Light, Cream, Dark, Black, Strong contrast, Strong contrast dark |

| Ready page | Letters | Lines | Spacing | Width |
|---|---|---|---|---|
| Usual | Usual | 1.7 | usual | usual |
| Airy | Usual | 1.95 | 0.03 / 0.1 | narrow |
| Clear letters | Clear | 1.95 | usual | usual |

"Light" is not in the picture but must exist: whoever chose the light theme on a dark system keeps it. Both apps test these numbers against `shared-cases/page-look.json`.

- The chosen letters apply to everything that is read (headings, lists, notes, footnotes, captions). Code stays in its own letters, buttons and menus in the system's. Signs that a font lacks come from the usual letters.
- The place is kept **by sentence**: the line in view stays at its height (`page/hooks/appearance.ts` with `keepPlaceWhile`; on the phone the sentence at the reading band).

### 2.3 Colours

| | background | second | text | muted | accent | sentence | its text | quiet |
|---|---|---|---|---|---|---|---|---|
| Light (today) | `#ffffff` | `#f3f3ef` | `#1c1f24` | `#5b636d` | `#1d5fae` | `#ffe58f` | `#1c1f24` | **`#686f78`** |
| Dark (today) | `#121417` | `#1c1f24` | `#e8e6e1` | `#a8adb5` | `#8ab8ff` | `#4d4214` | `#fff6d8` | `#82878f` |
| Cream | `#f8f1e1` | `#efe6d2` | `#2b2620` | `#5f5748` | `#1b5798` | `#ffe08a` | `#2b2620` | `#6d6452` |
| Black | `#000000` | `#121212` | `#e6e3dd` | `#a3a3a3` | `#8ab8ff` | `#3d3410` | `#fff3cc` | `#82878f` |
| Strong | `#ffffff` | `#ffffff` | `#000000` | `#333333` | `#003c8f` | `#ffe600` | `#000000` | `#444444` |
| Strong dark | `#000000` | `#000000` | `#ffffff` | `#d9d9d9` | `#9cc8ff` | `#3a3400` | `#ffffff` | `#b8b8b8` |

Computed today: every text pair has at least 4.5:1, and 7:1 on the two strong papers. The quiet grey of the picture (`#6b727b`) had only 4.37 on the second background, where boxed notes stand, so it is a little darker here (4.57). Error, warning and other colours come from Light or Dark, black and
white on the strong papers. A test holds every pair.

### 2.4 Letters and their licences
Both fonts are under the SIL Open Font License 1.1, which allows bundling. OpenDyslexic has a **reserved name**: a changed file, also one with letters taken out, may not be called that. So both are shipped **unchanged**, four files each (regular, italic, bold, bold italic), pinned by checksum, with their licence texts in both apps' lists.
Sizes today: about 0.66 MB on the desktop, about 1.0 MB on the phone. That is more than the 0.2 MB in the options page. The app does not claim that a letter helps against dyslexia, and the release notes say that no reader with weak eyes or dyslexia has tried it.

### 2.5 Quiet paragraphs
The paragraph that is read keeps its colour, the others take the quiet one; pictures stay. Only in the heard book. It changes with the paragraph, not with the sentence, without animation. Two blocks change, so the page is not laid out anew.

### 2.6 Phone: two fingers, screen on
- **Pinch** in the text: while the fingers move, only the picture of the page is scaled; at the end the text is laid out once at the nearest of the seven sizes and "Text 116 %" shows for a moment. The line between the fingers stays. A second finger ends a hold and takes the scroll; a tap or hold never comes out of a pinch.
  A− and A+ do the same for TalkBack and switch users.
- **Keep the screen on:** only while all of this is true: the switch is on, the book plays, it is the shown one, the page follows (or the Listen view is open), and the app is in front. Pause, scrolling away, leaving, a call or the sleep timer end it at once. Not over the lock screen.

### 2.7 Phone: the column fault
`ReaderText.kt:180` says `fillMaxSize().widthIn(max = 640.dp)`. `fillMaxSize` gives a fixed width, and `widthIn` keeps to what comes from outside, so the limit is lost. It shows on every phone on its side and on tablets. Swapping the two would leave the free sides dead for the finger.
**Cure:** the list keeps the full width and the rest goes into its `contentPadding`, added to the cut-out's. To be seen on a device before and after.

### 2.8 Stored, and the backup
- Desktop: new keys `lectrice.paper`, `.letters`, `.lines`, `.spacing`, `.width`, `.quiet`. `lectrice.theme` **stays and always holds the nearest old value** (Cream and Strong → light; Black and Strong dark → dark), so an older version that starts again looks right. `public/theme.js` reads the paper before the first paint.
- Phone: the same in its settings; `theme` keeps its four values.
- Backup, still `"version": 1`: `theme` as above plus one new object `"page": { "paper", "letters", "lines", "spacing", "width", "quiet", "screenOn" }`, and `"pauses"`. Older versions ignore fields they don't know (`BackupSettings` has no `deny_unknown_fields`, `core/lectrice-domain/src/backup.rs:56-81`) and drop a theme they don't know (`:91`), so they open the file. The
  core believes only values from the lists; one it doesn't know costs only itself, never the file.
- A phone's `screenOn` is not passed on through a computer; it comes back as off, the safe side.

## 3. Natural pauses

### 3.1 What happens today (measured)
Twelve invented sentences, voice "Fast", sherpa-onnx 1.13.8, once as today and once without its silence rule:

| Quiet | Today | As the voice makes it |
|---|---|---|
| Before the first word | 50–70 ms | 290–380 ms |
| After the last word | 80–110 ms | 430–560 ms |
| At a comma or a short stop | 40–90 ms (computed from the rule) | 210–430 ms |
| At a semicolon in a very long sentence | 110–120 ms | 580 ms |
| Inside "$3.5 million", which sherpa-onnx takes for the end of a sentence | 150 ms | 790 ms |

The rule: quiet parts over 0.2 s become a fifth (`silence_scale` 0.2, the default we use). Between two sentences an export so has 0.15 s, the same after a title. On the Linux desktop it is quiet for about 0.24 s in all: these 0.15 s, and 0.06 to 0.12 s for changing the clip.

### 3.2 The setting
**Short · Natural · Long,** Natural at first for everybody. Settings → Reading (desktop), → Listening (phone), with "Hear it" beside it: three invented sentences with a title.

Quiet that is heard between the last word and the next, at 1×; it gets shorter with the speed, as the speech does:

| After | Short | Natural | Long |
|---|---|---|---|
| a sentence, and between two list items | 0.15 s, as today | 0.4 s | 0.65 s |
| a paragraph, the end of a list, a cue, a caption, a footnote | 0.15 s | 0.7 s | 1.05 s |
| a title, and before one | 0.15 s | 0.85 s | 1.1 s |
| Commas | a fifth, as today | as the voice makes them, at most 0.2 s | as the voice makes them, at most 0.4 s |

Natural was chosen by ear on 2026-12-26; what this spec first called Natural is Long now. Measured with four technical books: they get 10 to 14 % longer with Natural and 18 to 24 % with Long.

### 3.3 How: one rule in the core
1. **The voice makes a neutral clip:** `silence_scale` 1.0 in each request, then our own trim: at most 60 ms before and 90 ms after the words (today's edges), quiet parts inside at most 400 ms. (0.2 in a request means "take the engine's value", so 1.0 must stand in the request itself.)
2. **The clip is cached and sent as it is,** without a pause.
3. **When it is given out,** the core adds the pause as silence at its end, and for Short and Natural also shortens the commas. `pause_after(document, sentence, read_aloud)` looks at the next sentence that is really read.
4. **An export** adds the same silence between the sentences, before the speed change.

Why silence in the clip and not a timer in the player: web views slow the timers of hidden windows, the sound's own clock doesn't; the speed shortens it by itself; and there is one rule for all. The longer clip also stays clear of the fault of old GStreamer with clips under a second.

- The answer says how long the added part is (`x-pause-ms`, exposed to the page; `pause_ms` for the phone), so the sleep timer's fade ends with the last word, not in the silence.
- The page tells how long changing a clip takes there (`gap`: 80 ms on Linux, measured in recordings on 2026-12-26; Windows **(to measure)**; phone 0. It is the time without any sound of the clips, not the silence that is heard), and the core subtracts it.
- After a jump there is no pause. After the last sentence of the book or of an export's range there is none.
- **Time left** and an export's expected size count the pauses. The number of characters per second (18) was measured with cut commas and must be measured again: `core/lectrice-app/src/speech/read_ahead_plan.rs:8`, `page/config/constants.ts:12`, `Progress.kt:9`. Cases: `shared-cases/pauses.json` (kind and length) and `time-left.json`.

### 3.4 Old sound
- **Cache:** nothing is thrown away. The key has no voice revision (`core/lectrice-domain/src/speech.rs:60-67`), and clips made before have the same edges, so the pauses are right with them; only their commas stay short. They go with the usual window of an hour. A prepared chapter on a slow phone stays usable.
- **The voice's revision stays the same,** on purpose. The computer helper refuses clips of another revision (`desktop/src-tauri/src/phone_helper/engines.rs:109-113`), so a new number would cut off every phone or computer that isn't updated yet. Old and new clips fit each other, and the phone adds the pause itself.
- **Finished exports** stay as they are and are played as they are; nothing is added while playing from a file. Their page says "This audiobook keeps the pauses it was made with."
- **Unfinished exports** of the older version have no setting and end as they began (Short), so a file never changes in the middle. New ones keep the setting of their start.
- The export's map marks where sentences begin. A pause belongs to the sentence before it, so chapters begin with their title.

## 4. The plain desktop annoyances, and known faults

### 4.1 The list

| No. | Today (read) | Will be |
|---|---|---|
| 1 | Library stops the voice, `page/App.tsx:22-24` | §1 |
| 2 | "Continue · 100 %", `RecentDocumentList.tsx:38` | "Finished", "New", or the percent |
| 3, 4 | Enter in Find does nothing, no key for the next place, `SearchField.tsx:18-29`, `config/shortcuts.ts:24-37` | §1.8 |
| 5 | Closing the list forgets the words, `ReaderScreen.tsx:89` | §1.8 |
| 6 | Ctrl F does nothing in the library | "Find a book" (§1.8). Windows' web view has a find field of its own: keep it closed **(to check)** |
| 7 | No time left in the list | "589 pages · 3 h 59 min left", at the speed and pauses that are set. Over an hour in steps of 5 minutes |
| 8 | No play button in the list | ▶ at each book; the heard one shows moving bars and pause |
| 9 | A PDF dropped on an open book vanishes, `page/App.tsx:28-36` | §1.9 |
| 10 | No Ctrl O | opens the file window on every desktop screen but under a question. Not in a browser, where the key is taken |
| 11 | The large card is always on top, `DropZone.tsx:109-116` | "Open PDF…" at the top right; the card only in an empty library. While a PDF is read, one line in the list with Cancel |
| 12 | Four fixed sleep times, `utils/sleepTimer.ts:2` | the four stay; − and + go to the next 5 minutes, "+15 min"; 1 to 180. − below 5 turns it off |
| 13 | No volume | a slider, 5 to 100 % in steps of 5, for this computer only, not in the backup. The fade must end at this volume; today it sets 100 % (`useSleepTimer.ts:114`) |
| 14 | Media display shows only the title | §1.4 |
| 15 | "Finished", then nothing | §1.6 |
| 16 | 28 voices, none can be heard | a list with a speaker at each voice; the book waits for the sample (§1.2) |
| 17 | A double-click on a word also jumps, `ReadingView.tsx:40-61` | a double-click selects. A single press waits 250 ms for a second one before it moves the voice; the sentence is marked at once |
| 18 | Never says when you will be done | "3 h 59 min left · done at 23:40"; without the clock over 12 hours |

For 2 and 7 the core stores, beside each book, how many characters lie before about 200 places of it, apart for text, code and tables, and footnotes, so the list needs no book text. Books without it get it when their row is first shown.

### 4.2 Faults

| Fault | What is known | State |
|---|---|---|
| Desktop: many quick jumps leave old sentences in the queue ("Preparing audio…" for long) | The desktop's bridge can't see that the page gave up a request (`page/api/client.ts:42-45` says so). Sentence requests carry no id to cancel them by (`page/api/audio.ts:5-8`), unlike search and page pictures, so each jump leaves up to three jobs that go first, lowest sentence number first (`core/lectrice-app/src/speech/worker.rs:409`) | cause clear from the code; show it in a failing test first |
| Desktop: the end of a note typed just before the window closes can get lost | Three candidates: "a note is open" hasn't reached the app yet; the 2 s limit (`desktop/src-tauri/src/window_close.rs:9`); letters typed while the card closes | **not proven**: reproduce first |
| Phone: a large import can end after a swipe | The import runs in the app without a service (`ImportQueue.kt:33-53`), so the system may end the process | clear; show once on a device |
| Phone: a voice sample plays on after leaving, and a second one that fails leaves the book paused | The player has no stop (`Voices.kt:31-36`); only the end of a sample goes on with the book (`CoreVoiceSamplePlayer.kt:83-90`), and `:61-64` returns before | clear |
| Phone: another model while paused keeps the old one in memory | `modelChanged` clears `loadedModelId` (`EngineHost.kt:226`), and `unloadLocked` returns when it is empty (`:216`) | clear from the code; write the test first |
| Phone: "previous" on the lock screen restarts the sentence | §1.4 | clear |
| Phone: the audiobook decoder stays open | it is closed only by stop and by swiping away (`Media3PlaybackController.kt:473, 487`), not when the source or the book changes | clear |
| `serde` 1.0.229 was withdrawn | pinned in the lock files, still works | take a newer one with the core |

## 5. Desktop: the voice in its own process

### 5.1 Why
sherpa-onnx ends the program that uses it on a bad file, a text that is too long, or a missing library; that is why `core/lectrice-infra/src/speech/kokoro.rs:77` checks so much before. Too little memory does the same. **After this, whatever the voice does, the app, the page and the place stay.**

### 5.2 Shape
A small program beside the app, `lectrice-voice`, as the PDF worker is one. One process per loaded model: the app's own, and the second one that a phone with another model may need. Both are made in one place today (`load_bundle_engine`, `desktop/src-tauri/src/composition/mod.rs:420`), so the new adapter goes there: it is a `SpeechEngine` like any other, and nothing above it changes.

Messages over its input and output, `[version][kind][length][payload]`, with a limit per kind that is checked before anything is reserved:

| Message | Holds | Limit |
|---|---|---|
| → Load | model folder, file kind, device, threads | 64 KiB |
| ← Ready | sample rate, number of voices, device in use, its name | 4 KiB |
| → Speak | number, voice, text, silence scale | 64 KiB |
| ← Clip | number, samples | 2 minutes, and what is possible for that text (`max_clip_samples` in `core/lectrice-link/src/limits.rs` has the rule) |
| ← Failed | number or "load", a reason from a fixed list | 4 KiB |

- The app trusts nothing: an unknown kind, another number than asked for, another sample rate, or samples that are no numbers end the process and count as a crash.
- **For the next version:** `device` is a list with one value now (CPU), the program's path is chosen per device, and the engine id does not name the device, so sound from both fits one cache. No setting is shown while there is only one device.

### 5.3 Its limits
No core file, not readable by other programs, no inherited handles, an almost empty environment, nothing written to disk, its own error output thrown away (sherpa-onnx prints words it doesn't know there). It ends with the app (on Linux by a signal of the system, on Windows by a thread that waits for the app, as in the PDF worker). On Linux it offers itself to the system first when memory runs out.
It must be of the app's own build, checked as for the PDF worker (`desktop/src-tauri/src/composition/worker_build.rs`). A sentence that takes longer than 20 s plus 0.5 s per character counts as a hang; the process is ended.
Quitting ends it at once instead of waiting for the sentence (`desktop/src-tauri/src/engine_host.rs:248-260`).

### 5.4 When it fails

| What | Does | The person sees |
|---|---|---|
| It dies or hangs in a sentence | started again, the same sentence once more | nothing, or "Preparing audio…" |
| The same sentence kills it twice, others work | the sentence is left out (§1.5) | the message about one sentence |
| It can't be started or loaded, twice | the voice is off, reading stops | **one** window: "Nothing on this computer can run the voice", the reason (too little memory, a damaged voice file, a missing program), "Try again", "Download the voice again". No new try before Play or "Try again" |
| It dies three times in ten minutes | as above | as above |
| During an export | the same tries; then the export pauses and keeps its finished parts | today's card "paused" |
| During work for a phone | the phone gets "busy" and speaks itself | nothing |

"After one more try" and "one window when nothing works" are the rules for the coming choice between CPU and graphics card: the second device then stands between the two tries and the window, and a change of device shows a small message.

**Targets:** from pressing Play to the first sound at most 50 ms later than in 0.3.1; at most 5 ms more per sentence; at most 40 MB more memory **(target)**.

## 6. Release files built on GitHub
**Windows, all of it there.** A Windows machine builds app, PDF worker, voice program and installer. FFmpeg is still our own build, made in a pinned Fedora container and equal to the pinned checksum. Then on a clean machine: install without questions → start → open an invented PDF → Play → listen → uninstall (nothing left but the library). And an update over 0.3.1 with a
library that must stay. "Listen" has three levels, as such machines have no loudspeaker: (1) the clip was made and isn't silent; (2) the page's sound element moves on; (3) a virtual loudspeaker records sound within a second after Play. 1 and 2 must pass; 3 is wanted, and the notes say if it was not possible.
The first result is compared with a cross-built one: file list, versions, checksums of FFmpeg and PDFium, registry entries ("Open with", never the default app).

**Android, built and tested there without a signature.** The key never goes to GitHub, not even as a secret. The file is downloaded, its checksum compared, signed on the maintainer's computer (`zipalign` for 16 KB pages, `apksigner`), and compared again: apart from the signature every entry must be the same. The checks of today run on the signed file.
A build without a key must be asked for by name, as with the debug key today (`app/build.gradle.kts`), so nobody publishes one by mistake.

All actions pinned by commit, read rights only, no secrets, every downloaded tool checked against a checksum. Linux stays as it is, plus the voice program in all three packages.

## 7. What this version prepares for the next

| Coming | Prepared here | Belongs here? |
|---|---|---|
| Own words, word mark | **The spoken text as a step of its own in the core:** from the shown sentence to what the voice gets, with the origin of every piece. Today `Sentence::spoken_text()` is handed to the voice in five places: `speak_sentence.rs:233`, `read_ahead.rs:294`, `prepare.rs:125`, `helper_fill/mod.rs:280, 319`, `exports/run.rs:387` | **Yes, the step itself.** Without it the word list would have to touch the same five places again, and one that is forgotten says a word differently in an export. It changes nothing that is heard |
| | The export's map hashes the text **before** this step (`exports/run.rs:380`, `audiobook.rs:42`), so old audiobooks keep matching | yes, as a test |
| | Common corrections on top of it: money, Roman numerals after names and "Chapter", "St.", "Dr.", "No." | **Yes, as the last package, and it can be left out** (question 1) |
| | Cache key with a word-list revision; ready ways as sounds; word times | no |
| Word mark | silence is no longer cut inside the speech library, so word times will fit | yes, by §3 |
| Start from a word | a press waits 250 ms for a double-click | yes, by no. 17 |
| Graphics card | §5.2 | yes |
| Margin notes | nothing | no |

## 8. Core, routes, versions
- New in `lectrice-domain`: `pauses.rs`, `quiet.rs` (trim, shorten, limit), `spoken.rs`, `reading_length.rs`; `BackupSettings` gets `page` and `pauses`.
- `GET …/sentences/{id}/audio` gets `pauses` and `gap`, answers `x-pause-ms`. `GET /api/voices/{id}/sample?pauses=`. `POST /api/documents/find`. Summaries get `isFinished` and `secondsLeft` parts. `RestoreBackupArgs.open_book` becomes a list. A missing `pauses` means Short, so an old client hears what it heard.
- Going back to an older version: page look and pauses are forgotten there or fall back as in §2.8; places, bookmarks and notes stay.
- The core is released first (tag 0.6.0); the apps can't be built from their pins before.

## 9. Privacy, access, battery, old systems
- **Never in a log:** titles, file names, search words, sentences, corrected texts. Log ids, counts, lengths, reasons. New spots to look at: the voice program, the book finder, the messages of the player, GitHub's test output (invented PDFs only).
- **Keyboard and screen reader:** everything new can be reached with Tab and has a name; the Aa panel closes with Esc and gives the focus back; choices are groups with arrow keys; a change is said once ("Letters: Clear"). TalkBack: actions for "Listen to …" and the player. 200 % letters on every new screen, light and dark. Nothing depends on colour alone. `prefers-reduced-motion`: the bars stand still.
- **Battery:** screen on only as in §2.6. The computer stays awake as today, now following the player instead of the reader. When nobody listens, no speech is made ahead (unchanged; the page tells the core only when the *heard* book ends). No polling for the small player.
- **Ubuntu 22.04 (WebKitGTK 4.1, GStreamer 1.20):** one sound element for the life of the page, never emptied while a clip opens, no clip put in before it is to be heard (`page/hooks/clipPlayer.ts:30-42`). WebKit lays out a whole book at once: a change of letters is drawn on the button first, then applied; **(target)** under 1 s in a book of 1,000 pages. No timer for a pause. The small player must not cause a new
  layout of the text.

## 10. Draft rules for the black-box tester
Changed: **R3.2** ends "… with no gap but the pauses that are set (R11.9)". **R5.1–R5.2** add: *with the pauses set at its start.* **R6.1** add: *time left, "New", "Finished".* **R10.1** drops "a search result". **R10.3** says seven papers, also on the phone.
**R10.4** adds: *other lengths from 1 to 180 minutes; the timer goes on when another book is heard.*

New: **11. Everywhere, page, pauses**
- **R11.1** While a book plays, no way through the app stops the voice: library, settings, find, another book, adding PDFs from anywhere, another voice. Another voice model makes at most one gap. Only you, the sleep timer or the end stop it.
- **R11.2** Writing a note, a voice sample and a phone call make it wait; then it goes on by itself.
- **R11.3** On every screen the same small player shows the book that is heard. Its name leads back to the sentence. It covers nothing that can't be scrolled free.
- **R11.4** Another book opens without a sound and keeps its own place. "Listen to {name}" or a press on a sentence changes over; the book before waits at its place, with a way back for 10 seconds. Long names are shortened at a word; screen readers say the whole name.
- **R11.5** Looking at a place found doesn't move the voice or the saved place.
- **R11.6** A sentence that can't be read is tried again, then left out with a message. Three in a row stop the voice with a message on every screen.
- **R11.7** Removing the book that is heard asks and says that the voice stops.
- **R11.8** Without a change by the reader, the page looks as in the version before (phone on its side excepted). Each choice shows at once, the line stays in place, all is kept after a restart and goes through the backup both ways. An older version opens a newer backup.
- **R11.9** Short, Natural and Long sound as in the table of §3.2, the same in player, export, phone and with the helper, within 0.1 s. On the Linux desktop changing the clip takes 0.06 to 0.12 s: that much more with Short. With Natural and Long it is taken off the pause, up to 2×.
- **R11.10** Phone: a line of text is at most 640 dp wide with the usual width. Two fingers change the size by steps. The screen stays on only with the switch, while it reads and follows.
- **R11.11** Desktop: ending the voice program at any moment never closes the app or loses the place; reading goes on at the same sentence.
- **R11.12** Installing over 0.3.1 (desktop) or 0.2.x (phone) keeps library, places, bookmarks, notes, settings, voices, prepared sound and unfinished exports.
- **R11.13** "Words from Lectrice" shows what is read in other words than it is written, with examples, and each entry has a switch. All are on at first. The page always shows the text of the book. A switch counts from the next sentence on, for every book, in listening, in
  new audiobooks and with the helper computer; an unfinished audiobook ends with the words it began with. Sentences that no entry changes are not made anew. The choice is kept after a restart and goes through the backup both ways. "I am" and "No. That's wrong." are read as they are written, and "St. Louis" is never a street.
- **R9.2** also holds for titles in the logs of the new parts.

## 11. Decided here
1. A paused book gives way when another is opened; only a playing one stays heard (§1.3).
2. The sleep timer survives a change of book (§1.4).
3. The desktop skips a sentence that fails, like the phone (§1.5).
4. A sample makes the book wait, on the desktop too. The pick named the note as the only exception, but two voices at once help nobody.
5. Playing from an audiobook file that is gone still stops; the phone doesn't change to its own voice unasked.
6. "Light" is a paper of its own (§2.2); the quiet grey is darker than in the picture (§2.3); fonts are shipped whole (§2.4).
7. The voice's revision number and the cache key stay as they are (§3.4).
8. Exports of a book that is only shown start from the library (§1.7).
9. No tray icon, no queue of books.

## 12. Questions

| No. | Question | My advice |
|---|---|---|
| 1 | Common corrections ("Henry VIII", "$3.5 million", "Baker St.") were promised for this version on the options page, but are not in the order for it. In or out? | In, small and as the last package. It can be dropped without harm |
| 2 | **One** PDF opened from the file manager while a book plays: only the message "… was added · Open", as picked, or show it at once? Since a shown book no longer stops the voice, both are possible | Show it: whoever double-clicks a file wants to see it. Until answered: the message |
| 3 | GitHub runs a workflow by hand only when its file is on `main`. May the workflow files be pushed before the version is ready? | Yes, only those files. Else the Windows and Android builds can only be tried at the very end |

## 13. Risks

| Risk | What we do | If it fails |
|---|---|---|
| Moving the player breaks the timing that old WebKitGTK needs | The hooks move whole, without a rewrite; the listening tests on Ubuntu 22.04 run after that step alone | keep the player in the reader's screen and keep that screen mounted but hidden |
| Two books in one controller on the phone | faults first, then the split, each with case tables | the phone keeps one book and only "added · Open" and the small player ship |
| A change of letters takes seconds in a long book | measured first, on Ubuntu 22.04, with 1,000 pages | a note "Changing the page…" and one layout per press |
| The voice program costs time or memory, or a virus scanner holds it | measured against 0.3.1; same-build check | a build switch puts the voice back into the app, as the PDF reader has one |
| Windows on GitHub can't play sound | three levels of listening (§6) | levels 1 and 2, and the notes say so |
| Natural pauses feel slow to some | three steps, "Hear it" | Short is today's sound |
| Corrections make something worse | a list of texts that must not change, whole library compared before and after | leave the package out |
| Much at the same time | the order in the plan: each part can ship without the next | pauses and page look go first |
