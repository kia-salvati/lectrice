# The player above the pages (package W1, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §1.1–§1.4, plan: W1. Before this, the playback hooks lived in the reader's screen, so the voice ended with it.

## Who is who
- **Heard book:** the one in the player, playing or not. **Shown book:** the one on the screen. Code that has to do with a document says which of the two it means.
- Which book is heard when another one is opened or listened to: `player/heardBookRules.ts`, cases for page and phone in `shared-cases/heard-book.json`.

| File in `frontend/src/player/` | Job |
|---|---|
| `playerStore.ts` | what is heard and what is shown, outside React; the only way to change it |
| `HeardBook.tsx` | runs `usePlayback` for the heard book. It draws nothing and stands once above the pages, in `App` and in `DesktopApp` |
| `useBookOnScreen.ts` | the book of a page: loads it unless the player has it, and shows it |
| `useSpeech.ts` | voices and engine, once for the whole app |
| `useReadingWaits.ts` | the reading waits (a note, a voice sample) and goes on, also when the page that asked is gone |
| `heardBookMemory.ts`, `bringBackHeardBook.ts` | the heard book after a reload of the page |
| `SmallPlayerOnScreen.tsx`, `PlayerNews.tsx` | what is seen of it on other screens: `small-player.md` |

`ReaderScreen` has the text, bookmarks and chapters of any book. `ReaderPlayer` has the pill and the ⋯ panel, only under the heard book.

## How it works
- `usePlayback` and the hooks under it are the same as in 0.5.1. After each of its renders `HeardBook` tells the store, and whoever shows something of it draws that: the reader every sentence, the library nothing.
- **For the next packages:** `usePlaybackOf(documentId)` is null while another book is heard. `usePlayer(select)` picks something from the store (never a new object). `listenTo(document, sentenceId?)` changes over and answers which book had to give way, for the message "… waits".
  `stopHearing(documentId)` ends the voice and resolves once the place is saved. `useReadingWaits(isNeeded, 'note' | 'sample')` makes it wait. Who waits for what: `page-review-cures.md`.
- **Another voice model:** the page isn't built anew any more. Voices and health are asked for again and the old answers count until the new ones are there, because the desktop's requests wait while it loads a model.
  What is ready is still heard, then "Preparing audio…", then the new voice. Without any engine the voice stops, and it doesn't begin by itself when there is one again.
- **A reload,** also after the page's process died: the window's `sessionStorage` knows the heard book. It comes back paused, whatever the screen shows, and the shown book doesn't take its place.
- **Two files that differ only in capitals can't be told apart on Windows,** so the rules aren't called `heardBook.ts` beside `HeardBook.tsx`, as the plan had it.

## The sound rules stand (`hooks/clipPlayer.ts`)
The package changed nothing in that file; later a lost end is found also where the position stops before it (`quality-of-life-page.md`, "The end that the rule didn't see"). One element for the life of the page, a clip isn't touched while it is opened, it goes in only when it is to be heard, and one that stands at its end is over. The element is emptied when nothing is heard any more
or another book takes over, no longer when a page goes.

## Quick jumps left old sentences in the queue
Shown first in `tests/speechQueue.test.ts`: 30 quick jumps left 31 sentences on a server that can't see a request being given up, as behind the desktop's bridge. Each request for a sentence has an id now and is cancelled by it. Only the sentences that are still wanted stay.
What has been answered is never cancelled.

## Tried in the real window (2026-12-26)
Core `061f93e`, invented books, a silent loudspeaker that is recorded, on a busy laptop. "Ubuntu 22.04" means GitHub's AppImage with its own WebKitGTK and GStreamer 1.20; "new" is Fedora 44 with WebKitGTK 2.54 and GStreamer 1.28.
Every sentence that was read is looked for in the recording: is it whole, in order, and how long is it quiet before the next one?

| | Ubuntu 22.04 | New |
|---|---|---|
| Play to voice, sentence not opened yet / paused in the middle | 0.25 s / 0.04 s (0.3.1: 0.24 / 0.04) | 0.25 s / 0.04 s (0.24 / 0.04) |
| 4 s in every way a clip can stand paused, then Play | never more than 0.26 s silent | 0.28 s |
| Quiet between two sentences (150 ms of it in the clips), book of 60 pages | 0.25 s (0.24) | 0.25 to 0.30 s (0.26) |
| the same, book of 1,000 pages | 0.36 to 0.47 s (0.38 to 0.42) | 0.35 to 0.46 s (0.41 to 0.54) |
| 8 minutes of reading on, without a touch | 101 sentences, all whole, longest quiet 0.55 s | 103, all whole, 0.45 s |
| Walking through the app meanwhile (library, other books, settings, find, letters, adding PDFs) | 195 moves in 8 minutes, 105 sentences, all whole, longest quiet 0.42 s | 224 moves in 10 minutes, 126 sentences, all whole, longest quiet 0.69 s |
| Another voice model in the middle of a sentence, there and back | longest quiet 0.27 s | 0.39 s |
| The page's process killed: in the library, on its page, over another book | the same book, paused at its place; Play works | the same |
| 400 times opened, played, jumped, changed over and left within moments | no freeze, 1,103 sentences asked for | no freeze, 855 |
| 30 quick jumps, until the voice of the last one | 4 to 6 s (0.3.1: 51 s) | 3 to 4 s (75 to 79 s) |

- **The freeze test notices the fault:** with the rule about a clip that is being opened taken out on purpose, the window hung after 46 rounds with the libraries of Ubuntu 22.04 and after 8 with the new ones.
- **Very short sentences** on GitHub's libraries with 20 programs that do nothing but count: 392 in 10 minutes, the reading never stood still.
- **In Chrome,** old and new page in turn, 30 sentences each: from the end of a clip to the next 41 and 45 ms.
- **WebKitGTK sends no permission request (preflight)** for the id of a sentence request, so it costs nothing there. WebView2 on Windows is not measured.

## What is left
- **A book of 1,000 pages can still make a hole.** While WebKit lays out its whole text (it is opened, or gets other letters), the page can't put in the next sentence. If one ends just then, it is quiet for up to 2.3 s, on a very busy laptop once for more than 4 s.
  Then the voice goes on by itself. The page never did this work in pieces; what is new is that a look at such a book can do it to the book that is heard. W5 measures it for the letters.
- Not tried: Windows, a real loudspeaker, more than one window of a browser.
