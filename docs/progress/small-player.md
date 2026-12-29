# The small player and what stands around it (package W2b, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §1.3, §1.4, §1.6, §1.7, §9. It draws what `player-rules.md` lists.

## What is where

| Part | File in `frontend/src/` |
|---|---|
| The small player, once per screen, wired to the store | `player/SmallPlayerOnScreen.tsx`, drawn by `components/SmallPlayer/` |
| Moving bars, for the rows of the library, too | `components/PlayingBars/` |
| "Listen to …" | `components/ListenButton/`, placed by `ReaderScreen` |
| "Start again" and "Library" in the book's own pill | `components/MiniPlayer/` |
| What the player tells | drawn by `player/PlayerNews.tsx`; read out and timed by `player/useNews.ts`, once, in `HeardBook` |
| The box of a message above the pill | `components/PillMessage/`, for bookmarks, too |

## Where things stand
From the bottom up: the pill, "Listen to …", messages above the pill (`PillOffers`), cards (`ToastCard`). Nobody knows the others: each says how much room it takes in `hooks/reservedRoom.ts`, and what stands above reads it.

- **A page or list** gets its free end from `<PlayerRoom>` in place of its outermost `div`: as high as the pill plus 24 px, and what gets the focus with Tab stops above the pill, too. Without a player it adds nothing. A book's text has its own room at its end and must not be put into one: a change would lay it out again.
- **A dialog** that covers the player needs nothing: the player under it is dead anyway. Only the settings have one inside, with `player` of `ModalDialog`; the dialog then stands above it, and the pill under it isn't seen (it stays there for the focus).
- **A message of a few seconds** goes above the pill: a kind in `utils/playerMessageText.ts` and `tellMessage(kind)`. One with a button or a longer life is a card in the corner (`DesktopCornerCard`, or `App` on the web): one at a time, in a `<ToastCard>`, which keeps clear of all the rest.
- `returnToSentence()` before a way to the heard book's page brings its sentence into view, also when that page is already there and the reader had scrolled away.
- `useKeptFocus(buttons)`: for buttons that take each other's place. The new main one gets the focus if the old one had it.

## Decided here
- In a book that is only shown "Chapters" stands in the strip at the top, as in the picked design; the pill there is another book's.
- While the chapters sheet is open, "Listen to …" makes way: the sheet stands on the pill.
- The pill of a finished book keeps the chapters and ⋯. Only the three buttons give way.
- "Nothing is read in this book" goes at once when the book is left or listened to.
- The state is told by a silent line inside the player, not by the announcer: under the open settings the page's announcer is dead.

## Tried in Chrome with the mock (desktop build with a stand-in for the shell)
- **The pill of the book itself is the same as before:** 22 steps at 1240, 900 and 400 px, old and new page: the same elements each time, and the 66 pictures are the same but for one pixel beside the text in one of them, a shade that only a program sees.
- **A new sentence draws the small player and nothing else.** React's work counted by component, and every change in the page watched: nothing of the library, nothing of a book that is only shown.
- **Nothing covers anything** at 1100 × 760 and 720 × 540, there also with letters of 200 %, light and dark, with a title of 200 characters, one in Arabic letters and an empty one, with the settings open, with messages and a card above.
- Keys: Space, Tab, Enter and Esc, also in the settings; the focus when a book ends, is begun again, or another one takes over. With reduced motion the bars stand still.

Not tried: the real window with WebKitGTK, Windows, a real screen reader. While the settings are open a message above the pill is not seen and not read out: it is under the dialog.

## The moment between two sentences is not drawn (`useShownStatus`)
Between two clips there is always a moment without one. The status was then `preparing`, and every player drew it at each sentence: "Preparing audio…" instead of the name, the sign for waiting instead of Pause (10 to 15 ms in Chrome).
The pill flickered and changed its width, a screen reader was told of it, and **a press was lost** when the sentence changed while the button was held: the browser gives no click if what was under the pointer is replaced before the release.
In the desktop window (very short sentences, WebKitGTK 2.50.4 and 2.54.5, load 7 to 21) 6 of 90 presses on the name were lost with each of the two, and none of 90 on the arrow back, whose content stays. With the cure none of 90 on the name either. The reader's pill has done it since the first version.
Now `status` says `playing` for the first 250 ms without a clip and `preparing` only after that, for whoever draws it. The sleep timer, the saved place and the settling of a jump still go by the exact one.
