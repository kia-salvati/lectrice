# The joined page in the real desktop window (page 0.6.0)

All parts of the page together, in the real window of the desktop app with a real voice, driven by scripts; the sound was recorded and every sentence looked for in it. Invented books only. 26 December 2026, a laptop without a graphics card for the window, 16 threads; the load stands beside the numbers.

**The two sets of libraries.** "AppImage": the ones GitHub packs, WebKitGTK 2.50.4 and GStreamer 1.20. "Laptop": WebKitGTK 2.54.3 with GStreamer 1.28 in the morning; the laptop was upgraded in the evening to **2.54.5 with 1.28.10**, and what was measured after that is marked. The two must not be mixed.

The night of the 27th: the same laptop, other programs were being built at the same time, so the load was high (15 to 38).

## Faults found and cured
- **Small dialogs had no body** in WebKitGTK 2.50 ("Remove" without text, "Rename" without field), also in desktop 0.3.1 (`bbe4a69`).
- **The reading could stop for good at 1.5x and 2x** with GStreamer 1.20: the end of a clip was lost and the position stood a little before it. Also in 0.3.1: 1 clip of 3,901 (`e52007d`; proof in `quality-of-life-page.md`).
- **A place found in the first lines** of a book lay under the folded sheet of chapters in a narrow window (`3a43ace`).
- **A press on the player was lost** when the sentence changed while the button was held: 6 of 90 on the name in the small player, on both sets; every player drew "Preparing audio…" for a moment between two sentences. Now 0 of 90 on both
  (`4734b6c`, `small-player.md`). The reader's pill has done it since the first version.
- **After the sleep timer the book stayed silent for good** with WebKitGTK 2.50.4: in the real window 7 of 8 times, with the cure 0 of 14 (2.54.5: 0 of 6) (`d9569a2`, `quality-of-life-page.md`). The page read on and said 100 %; only a move of the slider brought the voice back. The released 0.3.1 has it, too: with its own timer ("End of chapter") the voice was left at 1 to 10 % of its loudness in 4 of 10 rounds, and it has no slider.

## Pauses, wanted and heard
Middle values in ms after a sentence / a paragraph / a title. Wanted = the pause that is set, divided by the speed. 3 to 38 pauses for each number, at a load of 1 to 16.

| | | wanted | AppImage | Laptop, 2.54.3 | Laptop, 2.54.5 |
|---|---|---|---|---|---|
| Short | 1x | 150 / 150 / 150 | 208 / 215 / 208 | 200 / 206 / 203 | |
| | 1.5x | 100 / 100 / 100 | 119 / 119 / 135 | 110 / 108 / 115 | |
| | 2x | 75 / 75 / 75 | 101 / 98 / 91 | 108 / 96 / 100 | |
| Natural | 1x | 400 / 700 / 850 | 383 / 677 / 835 | 375 / 677 / 834 | |
| | 1.5x | 267 / 467 / 567 | 206 / 415 / 526 | 208 / 414 / 507 | 197 / 413 / 503 |
| | 2x | 200 / 350 / 425 | 151 / 309 / 380 | 157 / 312 / 373 | 179 / 337 / 404 |
| Long | 1x | 650 / 1050 / 1100 | 628 / 1027 / 1083 | 637 / 1043 / 1084 | |
| | 1.5x | 433 / 700 / 733 | 365 / 634 / 662 | 377 / 643 / 682 | |
| | 2x | 325 / 525 / 550 | 305 / 498 / 530 | 279 / 475 / 498 | |

All are within 0.1 s of what is wanted. Short is longer by the change of the clip, as the spec allows. **At a load of 20 to 28 the change of a clip takes about 0.1 s longer:** Natural at 1x was then 489 / 805 / 962.

## Play to the first sound, against 0.3.1
Taken in turns, load 5 to 14. "First": the sentence begins from its start (10 times each). "Goes on": Play in the middle of a sentence (6 times each). Middle (shortest to longest) in seconds.

| | First | Goes on |
|---|---|---|
| AppImage, 0.3.1 | 0.18 (0.15 to 0.23) | 0.04 (0.02 to 0.05) |
| AppImage, now | 0.16 (0.13 to 0.22) | 0.03 (0.02 to 0.08) |
| Laptop 2.54.3, 0.3.1's page | 0.19 (0.13 to 0.26) | 0.03 (0.02 to 0.04) |
| Laptop 2.54.3, now | 0.16 (0.15 to 0.19) | 0.04 (0.03 to 0.08) |

## Finding, scrolling, changing the look
How long the change from one clip to the next took, without the pause that is set: middle / longest in ms, and how many were longer than 250 ms (finding) or 300 ms (look). "The same": the book of 1,000 pages is on the screen and is read. "Another": it is only on the screen while another one with very short sentences is read, the hardest case.

| | AppImage, the same | AppImage, another | Laptop 2.54.3, the same | Laptop 2.54.3, another |
|---|---|---|---|---|
| nothing is done | 63 / 74, 0 of 10 | 51 / 99, 0 of 40 | 92 / 187, 0 of 11 | 40 / 507, 6 of 39 |
| Enter three times a second | 61 / 68, 0 of 14 | 89 / 350, 2 of 39 | 128 / 205, 0 of 14 | 69 / 490, 9 of 37 |
| Enter held | 73 / 95, 0 of 9 | 88 / 375, 6 of 38 | 209 / 320, 2 of 10 | 79 / 346, 3 of 39 |
| scrolling | 74 / 81, 0 of 8 | 64 / 157, 0 of 39 | 112 / 159, 0 of 8 | 60 / 311, 1 of 39 |
| load while finding | 1.7 | 8 | 6 | 6 |
| nothing, in the trial of the look | 65 / 99, 0 of 17 | 49 / 362, 1 of 36 | 72 / 87, 0 of 17 | 49 / 690, 14 of 66 |
| letters, papers, width … one after the other | 79 / 204, 0 of 27 | 66 / 656, 1 of 55 | 87 / 145, 0 of 27 | 95 / 790, 9 of 97 |
| load while the look changed | 1.5 | 1.6 | 1.6 | 7 |

No sentence was cut or left out. In the last column the longest gaps come as often when nothing is done: the page's thread was blocked again and again for 50 to 160 ms each time, at a load of 6 to 7. So it is not the look or the finding that costs them; what blocks it there is not proven.

## Old promises
- **In a great hurry between the books** (open, play, pause, jump, leave, 200 rounds on each set, load 10 to 30): never frozen, never loaded again; 647 sentences on the AppImage's libraries, 726 on the laptop's (2.54.3). Memory of the page's process at the end 132 and 202 MB. On 2.54.5 100 rounds more: 332 sentences, never frozen, 194 MB.
- **The page's process killed,** three times on each set: the same book at its place, quiet, and Play works.
- **Ends of clips at 2x,** very short sentences: AppImage's libraries, 8 minutes, 429 ends, none lost; laptop 2.54.5, 5 minutes, 239 ends, none lost.
- **A note written while a book is read from the library, a voice sample, the same PDF added again, two PDFs one after the other:** as the rules want it, on both sets.
- **A finished book** (after the upgrade, laptop 2.54.5): "Start again" brings the voice after 0.24 s (AppImage) and 0.19 to 0.21 s (laptop) and reads on without a hole for the 25 s that were recorded, both on its page and in the small player after another book and "Go back to it".

## Hours of moves at random
While a voice reads, a script goes through everything: library, finding a book, Play at another book, "Listen to", settings, look, finding with steps, chapters, the page viewer, bookmarks and notes, voice samples, pauses, words, sleep timer, volume, speed,
another voice model, the width of the window, the book of 1,000 pages, one PDF or several from outside, the window for files, the audiobook dialog and an export.
Every place that the page saves is looked for in the recording: is the sentence there, whole, and is it the next one?

| | AppImage | Laptop, 2.54.5 | AppImage, with the cured sleep timer |
|---|---|---|---|
| Time: at 1x, 1.5x, 2x | 30, 15, 15 min | 40, 10, 10 min | 10, 0, 15 min |
| Load | 8 to 38 | 5 to 28 | 16 to 38 |
| Moves | 631 | 602 | 268 |
| Sentences begun | 1,571 | 1,012 | 670 |
| Not whole, without a press | 0 | 0 | 0 |
| Not in order, without a press | 0 | 0 | 0 |
| Lost ends, all rescued | 9 | 0 | 4 |
| Pauses with nothing pressed | 1,253 | 725 | 546 |
| of them more than 0.3 s too long | 35 | 1 | 15 |
| Page's process, start and end (MB) | 107, 345 | 92, 275 | 115, 332 (most 538) |
| The program, start, most, end (MB) | 355, 2,349, 1,217 | 387, 872, 771 | 363, 1,112, 1,104 |

In the first hour a wrong path in the script kept the PDFs and the export out; the other two have them.
Four jumps in the first hour and two in the second came 0.1 to 1.6 s after a press of the script that hit the text or a chapter; they are not counted as faults.

**Silences that are longer than the pause that is set by more than 0.3 s.** What silences on purpose (a note, a sample, pause) is not in it, nor the start of a sentence whose speech had to be made after a jump (0.6 to 3 s).
In the first hour 35: 4 lost ends, 4 speech still being made or another model being loaded, 1 just after a jump; for 26 the cause is not proven, 24 of them at a load over 20, most 0.3 to 0.6 s, the longest 0.85 s. In the second hour 1, of 0.31 s, at a load of 25. In the third run 15, with 2 lost ends; 10 not proven, all at a load over 24, the longest 0.76 s.
They grow with the load: the middle pause of the first hour was 10 ms too long at a load under 10, 50 at 10 to 20, 96 at 20 to 30, 163 at 30 to 40.

**Once the page's process ended by itself,** in the third run, after 17 minutes at 2x with the book of 1,000 pages. The shell loaded the page again as it should: the same book at its place, quiet. There was no core dump, no line in the system's log, and the system had not run out of memory.
The next part says why.

**Private words.** After each run the program's log (19,043, 14,838 and 8,713 lines) and all that the page and the program printed were searched for every title, file name, search word, the notes and all 34,000 sentences of the books. Nothing was found.
("short" stands there as the name of the pause setting.)

## Why the page's process can end without a trace
**It is WebKitGTK 2.50 on a full computer, not the page.** A bare window with a page that has nothing of Lectrice ended the same way in 4 of 4 runs, after 58 to 192 s; in a fifth it was stopped at 40 ms to read the stack. Those runs make the rare case frequent: the page's process on one processor, the wheel turned as fast as it goes, text and pictures made and thrown away. With a slower wheel 70 s, or 150 s on four full processors, were not enough.
- WebKitGTK 2.50 has one real-time thread in the page's process, `EventDispatcher`; it hands on wheel events and the screen's refreshes. The system allows such a thread 200 ms without a rest and then kills the process (SIGKILL), without a word anywhere. `web-process-terminated` says "Crashed".
- To hand on an event the thread needs memory. If an ordinary thread of the page holds the lock of that piece of memory, WebKit waits for it with `sched_yield()`, again and again. A real-time thread gives way only to other real-time ones. When all processors are busy, the one who holds the lock doesn't get its turn. Seen in the stack: `RunLoop::dispatch`, `bmalloc_allocate_casual`, `pas_lock_lock_slow`, `sched_yield`.
- **2.54.5 can't do it:** its thread is an ordinary one with a better place in the queue.
- So it can happen in the AppImage (it brings 2.50.4) and where the system has such a WebKitGTK, also with 0.3.1. The end in the third run left the same traces, at a load of 29. It was not seen again in Lectrice itself, so that it was this one is very likely, not proven.
- **From outside it can be cured:** an ordinary user may make the thread an ordinary one (`sched_setscheduler`, `SCHED_OTHER | SCHED_RESET_ON_FORK`), which is what WebKitGTK 2.54 does itself. With that 0 ends in 420 s and 152,560 turns of the wheel; without it none of the runs came further than 58,480. It would belong to the shell, which has to do it again
  after each load of the page and whenever a hidden window is seen again, because WebKit makes the thread real-time anew then. Not built.
- **What is kept when it happens** (process killed in the real window): the book, the place and the bookmark; the reading stops and Play goes on. A note that was typed without a rest of two seconds was lost as a whole, twice of twice. Now each letter is kept at once in the window's session, and the page that comes back saves it: 93 of 93 letters, twice of twice.
- **The reading goes on by itself** since 29 December, see the next part.

## The reading goes on by itself after such an end
Built on 29 December 2026 (spec §1.10). The page keeps in its window's session whether the book is read, when it was last heard of, and how far the sleep timer is; a page that is left or loaded again on purpose takes that back. The page that comes after an end without such a goodbye goes on with Play's own way.

In the real window (page and shell of that day, core `dad9d56`) the page's process was killed while the sound was recorded, and every sentence was looked for in the recording. Load 6 to 20.

| | AppImage | Laptop, 2.54.5 |
|---|---|---|
| Ended while it read: on its page, in the library at 1.5x, beside another book | 7 | 5 |
| Quiet until the voice was back | 0.9 to 2.1 s | 0.9 to 1.2 s |
| The sentence that was cut is heard again, whole, and the next ones follow | 7 of 7 | 5 of 5 |
| The third end in a row | paused, Play works | paused, Play works |
| Paused; a note being written (it is kept); in the middle of the sleep timer's fade; a new start of the app after it was killed | quiet, 4 of 4 | quiet, 4 of 4 |

Speed and volume were as before; a timer of 30 minutes said 28 after two ends. After the fade the timer was off, and Play was as loud as ever.

- **Not more than twice in a row,** with less than five minutes between: the shell loads the page again three times and then gives it up. If it is the reading that ends the page, the third page must be one that can be used.
- **In a browser it stays paused.** A doubled tab gets a copy of the window's session, and a browser that is opened again brings it back: both look like an end without a goodbye.
- Not tried: a web view that refuses the sound (only in the tests: paused, no message, Play works), Windows, and an end that came by itself.

## The reading that stopped after a change of the speed
Found by a tester on 29 December, cured the same day. With the AppImage's libraries the player said that it played, stood at the same sentence, and nothing was heard, for good and without a word. Pause and Play didn't help, "next" did.
The released 0.3.1 has it, too: 6 times in 51 changes.

**It is a fault of PulseAudio's client library, not of the page.** Shown in three steps:
1. **A bare window with nothing of Lectrice.** Six elements play one clip after the other, and the speed is changed at random: 16 of 70 clips stood for good after 372 changes. The element says `paused` false, `ended` false, `seeking` false, `readyState` 4, the speed that was set, all of it buffered. Pause and Play,
   another speed and another place change nothing; another clip does.
2. **GStreamer's log of such a stop.** WebKitGTK changes the speed by going to the present place at the new speed; for that the sound is stopped and started again. Ten ms later all is ready and plays, but the clock of the sound output says 802,053 hours, and all that follows of the clip is planned for that hour.
   A clock of sound never goes back.
3. **The library alone,** without GStreamer or a browser. A stream plays, is stopped, started again and asked for its time.

| Asked so long after the start | 0 µs | 20 µs | 50 µs | 100 µs | 200 µs | 500 µs | 2 ms |
|---|---|---|---|---|---|---|---|
| 15.99.1 (Ubuntu 22.04, the AppImage), impossible times | 27 of 27 | 21 of 28 | 18 of 28 | 7 of 28 | 4 of 28 | 1 of 27 | 0 of 26 |
| 16.1 of Debian 12 | 26 of 27 | 26 of 28 | 19 of 28 | 4 of 28 | 2 of 28 | 0 | 0 |
| 16.1 of Ubuntu 24.04, 17.0 (Debian 13, Fedora 45) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

In `pa_smoother_2_get` the time since the start is "now" minus "when it started", and the start is set a little into the future, by the time a message needs to the sound server. Until that moment the difference is less than nothing, in numbers that can't be less than nothing. PulseAudio 17 asks first.
The way to the server takes 0.1 ms on a quiet computer and 1 ms on a busy one. WebKitGTK asks for the position just then when it hears that the clip plays, and so does the page now and then.

**Which clips it hits.** Often the first hit makes only the position wrong and the sound goes on; the next stop and start of the same clip takes the impossible time for its beginning, and then it is silent for good. So it came mostly with several presses in a row (8 of 9 of the tester's).
One change can be enough: 16 of 667 clips in the bare window that were changed once, 0.3 s after their beginning. Pause and Play is the same stop and start, but alone it was not seen to stop the reading in the app (120 times).
A clip that is new can't be hit: 1,086 clips at 1.25x to 2x without a change of the speed, no impossible time. So reading at a fixed speed never had this fault, and the rare stop at 1.5x and 2x of before was another one, the lost end.

**The cure** (`hooks/clipPlayer.ts`, `utils/restOfWav.ts`): with WebKitGTK a clip that was heard is never started again. A change of the speed and Play after a pause put in what is left of it as a new clip. The WAV is cut, so nothing has to be fetched or searched for.
The voice follows 0.15 s after the last of several presses; the number changes at once. A change that waits is never lost: the clip that comes next begins with it. Windows and browsers do as before.

What it costs, from recordings of a tone that tells the place in the clip, 16 or 32 tries for each number, in ms: middle (least to most).

| | AppImage, load 2 to 5 | AppImage, load 12 to 16 | Laptop 2.54.5, load 2 to 5 | Laptop, load 12 to 16 |
|---|---|---|---|---|
| Silent at a change of the speed, before | | 5 (0 to 8) | | 2 (0 to 7) |
| now | 34 (33 to 45) | 85 (67 to 152) | 31 (31 to 37) | 72 (53 to 90) |
| From Play after a pause to the sound, before | | at once | | |
| now | 36 (27 to 52) | 49 (20 to 74) | 22 (17 to 32) | |

Before, a change said up to 44 ms of the clip twice. Now it is 7 ms twice to 20 ms lost at most, 1 to 3 in the middle, which is as exact as the tone can be read.

**The page's own watch.** It looked for ends that nobody told, but only in the last half second of a clip. Now a clip whose position stands for three seconds anywhere goes on anew from there, three times at most for one sentence; then the page says that the computer can't play sound. Healthy clips stood 0.1 s at most at a load of 57 to 70,
and 0.5 s when twelve began at once. It does nothing while the book is paused or waits, while a sentence is made or a clip is opened, and a look that comes much too late counts little, so a computer that slept or is slow starts nothing anew.
With the cure taken out it met three real stops in 414 clips and brought all three back.

**Before and after.** "Changes" are one to eight presses in a row. App: the tester's script, a silence of more than five seconds counts. Bare window: the page's own player file in it, ten clips at a time, pauses in between.

| | changes | load | stood for good |
|---|---|---|---|
| App, 0.3.1, AppImage | 51 | 7 to 10 | 6 |
| App, before, AppImage | 220 | 4 to 19 | 3 |
| App, before, laptop | 220 | 4 to 12 | 0 |
| **App, now, AppImage** | 900 | 2 to 40 | 0 |
| **App, now, laptop** | 600 | 2 to 16 | 0 |
| Bare window, before, AppImage | 964 | 4 to 29 | 5, and 21 lost ends |
| one change in each clip | 667 | 25 to 30 | 16 |
| **Bare window, now, AppImage** | 954 | 6 to 20 | 0, and 1 lost end |
| one change in each clip, then Pause and Play while the rest is being opened; the watch taken out | 4,390 | 20 to 30 | 0 |

In the app Pause and Play 150 times, now and then with another speed in between, load 1 to 12: never silent; from the key to the voice 60 ms in the middle and 155 in nine of ten (before, load 9 to 17: 15 and 250).

**An hour at 2x with nothing pressed,** AppImage, very short sentences, load 4 to 26: 6,052 sentences, no silence over 2.5 s, one of 1.2 s, 99 of 100 pauses under 0.32 s. The sound server saw two streams for each clip from the first to the last, so the watch never started one anew.

**With the window minimized,** WebKitGTK (both versions) tells the page that it is hidden and runs its timers once a second, also while sound plays; a window that is only covered is treated as if it were seen. The next clip doesn't wait for a timer, but the look for lost ends does.
There a look counted a tenth of a second at most, so an end that was lost up to half a second before the clip's end was noticed after ten seconds; now after two to three.
In the app at 2x, three to seven minutes each, seen, covered and minimized, on both sets (load 6 to 19): 2,137 sentences, all in order, no pause over 0.4 s.

**Not explained:** one stop in the first 553 changes in the bare window on the laptop's libraries, where PulseAudio is version 17. It didn't come again in 23,992 more. The watch would bring such a clip back. And one more run of the last scene in the table never reached its end, before it could say where a clip stands; in the 4,390 clips after that nothing stood.

## Seen, not changed
- **After a click on a chapter in the list the keys stay with the list:** B does nothing, and Space presses the chapter again, so the book jumps back to its beginning instead of pausing. That is the rule for `data-own-keys` in `useShortcuts`.
- **The accessibility tree of WebKitGTK gives the name in the small player a box 115 px too wide to the left,** over the buttons before it, on both sets. A press by a screen reader works (5 of 5); a program that clicks into the middle of the box misses it.

## Not tried at all
Windows; a real loudspeaker or headset (the sound was recorded inside the computer); media keys and the lock screen; a screen reader; a window with a graphics card; several screens or a scaled one.
