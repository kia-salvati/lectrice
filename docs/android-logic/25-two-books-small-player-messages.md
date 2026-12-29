# 25 · Two books, the small player, messages

Status: **built** (for version 0.3). The phone and the computer follow the same rules: `docs/2026-12-25-player-page-pauses-spec.md` §1.

## 1. Goal

**Only the listener, the sleep timer or the end of the book stops the voice.** While a book is read, the user can go to any
screen, look at another book, add PDFs and change settings. A **small player** shows and controls the book that is read
wherever its own pill isn't there. What the app has to say appears in **one place**, on whichever screen the user is.

Words used in all files:

| Word | Meaning |
|---|---|
| **Heard book** | The one book that the player holds, playing or not. There is at most one. To it belong: the place that is saved, the sleep timer, the lock screen and all media buttons, read-ahead, the computer helper, the way back after a jump |
| **Shown book** | The book whose reader is on the screen. To it belong: its text, chapters, search, bookmarks, notes, the pages of its PDF |
| **Listened to** | The heard book plays, its speech is being made, a call has the sound, or it waits for a note that is written or for a voice sample. It goes on by itself |
| **At rest** | The heard book is paused, finished or stopped |
| **Played** | Play was accepted for the heard book since the app started, or it was brought back after a restart (§3.7). A book that was only opened isn't "played" |

Most of the time the heard and the shown book are the same.

## 2. User flow

1. Book A is read. The user goes back to the Library: A reads on, the small player stands at the bottom, and A is the first
   row with moving bars (file 02).
2. The user taps book B: it opens at its own place and A reads on. Nothing in B is highlighted. At the bottom stand the small
   player with A and, above it, **"Listen to {B}"** with a round button for B's chapters and search (file 04 §3.9).
3. The user presses "Listen to {B}", or a sentence in B: A reads on until B is ready, then B plays. For 10 seconds a message
   says **"{A} waits at p. 265"** with **"Go back"**.
4. "Go back" → A is heard again at its place. B stays on the screen.
5. A press on the words in the small player → A's reader, with its sentence in view.

## 3. Rules & logic

### 3.1 Which book is heard

| The heard book is | Another book is **opened** | Another book is **to be listened to** |
|---|---|---|
| none | it becomes the heard book, paused at its place | it plays |
| listened to | it is **only shown** | it takes over and plays; "Go back" lets the one before read on |
| at rest, and was played | it becomes the heard book, paused | it plays; "Go back" brings the one before back, paused |
| at rest, and was only opened | it becomes the heard book, paused | it plays, without a message |

- **To be listened to:** "Listen to {title}", the play button of the Continue card, "Listen" after an audiobook was linked,
  "Listen from this file" on an export page that was opened from the Library (file 10 §3.13), a sentence pressed in that book's
  text, and "Play from here" in the menu of a held sentence.
- **Only a look:** opening the book from the Library, "Open" in a message, a PDF that opens by itself (file 03 §3.4), and in a
  book that is only shown also a chapter, a bookmark or a place that was found: they move the view, not the voice.
- Opening the heard book shows it with its sentence in view. The voice doesn't notice.
- The player alone decides, when a book is opened and again when it is ready to go in. Screens ask the player; none compares
  two books by itself. The cases stand in `shared-cases/heard-book.json`; the phone and the web page both run them.
- A book that is only shown never saves a place. It counts as opened, so it moves up in the Library.

### 3.2 A book on its way

Loading a book takes from no time to a minute (its text may have to be cleaned anew, file 03 §3.4).

- The player knows the wish from the press on. The book before reads on until the new one is ready. Nothing is paused in
  between; it is only silent until the first sentence of the new book is made.
- The last wish counts. Whoever presses "Listen to" at B and then at C hears C; the message is about the book that was heard.
- A book C that is opened while B is about to take over is only shown.
- **Pause**, a stop key, a headset that is pulled out, another app that takes the sound for good and the end of the sleep timer mean
  silence, also for a book on its way: one that was only to be listened to doesn't come any more; one that somebody has
  opened, or "Go back", comes paused.
- Only what happens after the wish counts. If another app has had the sound for a while, "Listen to" takes it back and works as
  ever.
- Play pressed for the heard book while another one is only being opened: the heard book plays, the other one is only shown.
- During a phone call the new book comes in and speaks after the call.
- A book that can't be loaded costs the one before nothing: that one reads on, and a message says "{title} couldn’t be opened".
- A book whose audiobook file is gone takes over all the same and stands there with its banner (file 23 §3.7).

### 3.3 Taking over and "Go back"

When a book takes over:

- The place of the one before is saved with the sentence that was heard last.
- Speech is made ahead for the new book only (file 08 §3.3); the lock screen shows it (file 09 §3.8); the sleep timer goes on
  (file 15 §3).
- Without a pressed sentence the new book starts at its newest place (file 13 §3.5), after a long pause a sentence or two
  earlier. With one, it starts there; if that is more than five sentences away, "Back to p. …" leads to its own place.

"Go back":

- It is there for 10 seconds in which somebody could see it (§3.6), and works once.
- The book before is heard again at its place. It plays if it was listened to when it gave way, else it is paused, or Finished if it was
  read to its end (file 13 §3.4). It is also the one that a restart brings back.
- **Play pressed while the book before is still on its way back** is meant for that book: it plays once it is there, also if it had been
  paused. Until then, a moment at most, the voice can be heard in the book that is still in the player.
- The place of the other book is saved. That book stays on the screen, only shown. No new message comes.
- When the time is over, or the book before is removed, there is no way back any more.

### 3.4 The reader of a book that isn't heard

File 04 §3.9.

### 3.5 The small player

**Where:** Library, Settings, Words, Storage, licenses, the voice model pages, the download, Computer helper, the export page that was
opened from the Library (file 10 §3.13), and the reader of a book that is only shown. Not in the heard book's own reader (the pill is
there) and not on Welcome. The Storage screen that Android's own settings open has none.

**When:** as soon as the heard book was played. It has no ✕. It goes when the book is removed, when another book is opened while
it is at rest, and when the app is swiped away while nothing is read.

**Hidden** while a sheet, a question or a viewer covers the screen, while the speeds beside a held ⏯ are open, and while the
keyboard is up.

| The heard book | Words | Buttons |
|---|---|---|
| plays | moving bars, "{title} · p. 265" | previous, pause, next |
| plays, but a call has the sound | the same, the bars stand still | the same |
| is paused, or waits for a note or a voice sample | "Paused · {title}" | previous, play, next |
| is preparing or catching up | "Preparing audio…" | previous, pause with a turning ring, next |
| is finished | "Finished · {title}" | "Start again" and "Library"; in the Library only "Start again" |
| has stopped: no voice, no sound, three sentences failed, audiobook file gone | "The voice stopped" | none |

- **A press on the words** leads to the heard book with its sentence in view, also when the reader had scrolled away. A banner
  that was closed there is back (file 12 §3.1).
- **Place and size** are those of the reader's pill: 12 dp from the sides and the bottom, 56 dp high (72 at 200 % font). In the
  Library it ends 84 dp from the right edge, and the round button keeps its place. It stands still while screens change.
- No ⋯, no hold, no swipe, and it never shrinks to a button. A moon stands before the words while the sleep timer is on, on
  screens at least 400 dp wide.
- **Titles** are at most 28 characters long here, in "Listen to …" and in messages: the whole title if it fits; else the part
  before ":", " - ", "–", "—" or "(" if that has at least 8 characters; else the first whole words and "…". The colon of a time
  doesn't divide a title. Cases: `shared-cases/short-title.json`. TalkBack gets the whole title.
- **Too narrow:** first the bars go, then the page, the moon, "Start again" in words (it becomes the round button), "Library",
  previous, next, and at last "Paused" or "Finished". The name keeps at least 120 dp. What has gone stays an action for
  TalkBack.
- **Room:** each page can be scrolled until its last line stands above the small player, and buttons that are fixed at the
  bottom stand above it.
- **TalkBack:** a group "Player" after the page. The words are a button "Back to {whole title}, page 265". Only a change of state
  is said ("Playing", "Paused", "Preparing audio…", "Finished", "The voice stopped"), never a new page.

### 3.6 Messages on any screen

One bar for everything that isn't about the screen itself. One message at a time, in this order:

| Order | Message | Button | Seen for |
|---|---|---|---|
| 1 | the screen's own: "Bookmark deleted", "Removed “…”." with their Undo, and other snackbars | as in their files | as in their files |
| 2 | "{title} waits at p. 265" | "Go back" | 10 s |
| 3 | "{file} was added" · "Already in your library" | "Open" | 8 s |
| 3 | "2 PDFs were added" | — | 8 s |
| 4 | "Your place isn’t being saved: your phone is out of space. Free some space, and Lectrice saves it again." or "Your place isn’t being saved. Lectrice couldn’t write to the phone’s storage. It keeps trying." | — | 4 s |
| 5 | "{model} couldn’t be loaded. Lectrice goes on with {other model}." or "There isn’t enough free memory for {model}. Lectrice goes on with {other model}." | — | 4 s |
| 6 | "One sentence couldn’t be read. It was left out." · "Your computer isn’t reachable. The phone carries on by itself." · "The sleep timer is off: this book has no chapters." · "{title} couldn’t be opened" · "A PDF couldn’t be added. The library says why." | — | 4 s |

- A message further up comes at once. The one that was there waits and has the rest of its time afterwards.
- What a screen says itself goes first, because it answers what somebody has just done, and the time for its Undo runs out. The book
  that waits loses nothing by it.
- Two of the same line: the newer one takes the place. PDFs that were added are counted together instead.
- **A message about an added book goes when that book is removed** ("{file} was added", "Already in your library"): there is nothing to open
  any more. "2 PDFs were added" has no button and stays.
- **The time runs only while somebody can see the message:** the app is in front and unlocked, and nothing covers the bar (a
  sheet, a question, a viewer, the keyboard). It also stands still under a finger or the focus. Where Android's setting asks for
  more time to act, the message stays longer. Nothing is shown on Welcome or over the lock screen.
- **Too late:** the way back ends after 2 minutes out of sight. A message of line 6 that nobody could see for a minute is
  dropped. Those of lines 4 and 5 wait until somebody has seen them; line 4 goes when places are saved again.
- **Where:** 12 dp above the small player; in the Library above the round button and above its open menu; in the reader above
  its pill and the chips; in the open Listen view above its buttons (file 06 §3.5); else 16 dp above Android's bar.
- TalkBack says each message once, with the whole title ("Go back to {title}").

### 3.7 Screens, larger letters, restart

- **There is one reader at most.** A book that is opened puts its reader in the place of another book's reader and of all that
  stood above that. If its own reader is there already, the app goes back to it. Back then leads where the user was before: to
  the Library, or to Settings or an export page (file 10 §3.13) when the book was opened from there.
- **Larger letters or another language in Android** build the window anew: the screens, an open note, the heard and the shown
  book stay.
- **Android ended the process** and brings the app back: the screens come back. If the heard book was played, it is brought back,
  **paused**; a shown book stays only shown. If no book was played, or it is gone, the shown book becomes the heard one, paused. A
  book that was started from a headset meanwhile stays the heard one. While the heard book is still on its way back, the Library shows
  no Continue card (file 02 §3.1).
- **The user starts the app anew,** after a swipe for instance: it begins in the Library, and no book is brought back. The small player
  is there only if the player still has its book, as when that is read on after the swipe; else the Continue card is.
- **Swiped away:** file 09 §3.4. The reader and the export page of a removed book close (file 21 §3.2).

## 4. States

The states of the small player: §3.5. Of the reader: file 04 §3.9.

## 5. Edge cases

- **A note is begun in the shown book:** the heard book waits and goes on afterwards, as with a note of its own.
- **A book is renamed,** also by a restored backup: the small player, the lock screen, its page and a message about it show the new name at
  once. That goes for the heard book, the one that waits for "Go back" and one that is on its way.
- **The heard book is removed while another one is about to take over:** that one comes, and the sleep timer goes on with it.
- **The next book's first sentence isn't made yet:** on a slow phone it can be silent for some seconds after a takeover, as after
  every Play at a new place.
- **An export or Prepare** of either book goes on (files 10 and 14).
- **A backup is restored:** file 13 §5.

## 6. Where it lives

| Piece | Module |
|---|---|
| Which book is heard: `HeardBookRules`; short titles, words of the small player; order and clock of the messages: `AppMessages` | `core:model` |
| `PlaybackController`: `look`, `listenTo`, `goBackToWaiting`, `forgetWaiting`, `closed`, `bringBack`, `stopFor`, `readAgain`, `setAudioSource`; `state`, `waiting`, `notices` | `core:model`; `Media3PlaybackController` in `core:playback` |
| What the book on the screen is to the player: `Stand` | `feature:reader` |
| `SmallPlayer`, `ListenButton`, `MessageBar`; who covers the screen: `ScreenCover` | `core:designsystem` |
| `AppFrame` (small player and messages above all screens), `MessageCenter`, `ImportedBooks`, `Navigator`, `OpenScreens` | `app` |

## 7. Data and persistence

Nothing of its own on the disk. The window's saved state holds the open screens and whether the heard book was played; which
book that was is `lastPlayedDocumentId` (file 09 §7).

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Reading goes on wherever the user goes; the small player on every other screen | user (design option A) | 2026-12-25 |
| The button on another book names that book: "Listen to {title}" | user | 2026-12-25 |
| A PDF opened from another app is shown at once, and the old book is read on | user | 2026-12-25 |
| "Listen to {title}" starts at the book's own place, not at the chapter that is looked at | Opus | 2026-12-26 |
| A place that was found is only looked at, in the heard book too | Opus | 2026-12-25 |
| The way back is there for 10 seconds that could be seen, at most 2 minutes out of sight | Opus | 2026-12-26 |
| A screen's own message goes before the one with "Go back" | Opus | 2026-12-27 |

No open questions.

## 9. Done when

- [ ] Every case of `shared-cases/heard-book.json` and `short-title.json` passes on the phone.
- [ ] While a book is read, opening, adding and removing other books and going to any screen leave no gap in the voice.
- [ ] "Listen to" takes over, "Go back" brings the first book back within a sentence of its place.
- [ ] "Go back" to a paused book and Play right after it: that book is heard as soon as it is there, and doesn't fall silent.
- [ ] A backup with other names is restored while one book is heard, another one shown and a third one waits: all three have their new
      names.
- [ ] Pause, a pulled headset or the sleep timer while a book is on its way: silence, until somebody presses something.
- [ ] On every page the last line and the fixed buttons can be used with the small player there, at 360 dp and 200 % font.
- [ ] No message is seen over the lock screen; the one with "Go back" is there after unlocking.
- [ ] No title, file name or sentence in the logs.

## 10. Design screens

`design/2026-12-25-next-version-options.html`, part 3, the options marked A.
