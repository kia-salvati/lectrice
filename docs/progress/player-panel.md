# The ⋯ panel: "done at", volume, sleep timer, voices (package W6a, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §1.2 (a voice sample), §1.4, §4.1 no. 12, 13, 16, 18. It goes on from `player-rules.md` and `library.md`.

## Done at
`formatTimeLeftWithClock`: now and the minutes that are shown, so the clock on the wall and the line add up. Up to 12 hours. The seconds are those of `utils/timeLeft.ts`, so speed and pauses are in them. While the book is paused the line looks at the clock every 10 seconds (`TimeLeft`).

## Sleep timer
- `SleepChoice` is any whole number of minutes now, 1 to 180. What −, + and "+15 min" set is `sleepAfterPress`, from the minutes that are shown; the new time begins at once. Cases: `presses` in `shared-cases/sleep-timer.json`.
- The closed menu says "28 min", "Chapter" or "< 1 min" (this sentence is the last). "Stops at 23:41" is its tooltip and is read out with it.

## Volume (`hooks/loudness.ts`)
- **Nothing else may set `audio.volume`.** It is the volume that is set times the fade. `setFade(audio, part)` is for the sleep timer; every element that speaks is made with `withSetVolume(createClipPlayer())`.
- `lectrice.volume` in the browser's storage, not in the backup. Anything that is no volume counts as 100 %.
- **A trap in WebKitGTK:** an element whose volume was never changed gets the last volume the sound server remembers for the program. Measured with WebKitGTK 2.54 and a recorded silent loudspeaker: the program ended in the middle of a fade,
  and the next start was silent, with `volume = 1` set by the page. That could happen before this package, too. So `withSetVolume` changes the volume once at the start, also to 100 %; then the first clip is as loud as it should be.
- Measured there, too: 50 % is half as loud as 100 %, 5 % a twentieth, in each new clip and after a fade.

## Voices (`player/useVoiceSample.ts`)
- The list takes the place of the panel (`VoicesPopover`, `VoiceList`). The voice that reads is the radio button, the one that is heard the speaker beside it. Whoever uses `useVoiceSample` gets `useOneVoice` with it.
- The hook lives in the part of the page that shows the speakers. When that goes, the sample is cancelled on the server and silent, and the book goes on in the middle of its sentence.
- Samples have an audio element of their own, with the rules of `clipPlayer.ts`. What it still tells about the sample before doesn't count for the next one.
- Lists can stand over each other (the settings over the panel), so the one sample that runs is held outside of them (`player/samples.ts`): a list that goes ends only its own.
- `useReadingWaits` counts who has the book wait: a sample that ends while a note is written doesn't bring the book back. (Shown first in a test.)
- The first-run screen of the desktop uses the same hook. A sample ends there with the screen; it used to go on in the library.
- Keys: the focus is on the voice that reads when the list opens, Tab leads to its speaker, Escape goes back to the panel and the focus to "Voice".

## Decided here
- The list takes the whole panel, not only its lower part as in the picked picture: with 28 voices, in a small window and with large letters there is too little room left. The languages stand as headings, as in the menu before.
- The time that is left has a line of its own under the slider. Beside it there is room for the shorter words only, and the panel would change its height with them.
- The panel stands in the middle over the pill, as in the picture, and no longer at its right end. The pill's words get longer when a sample makes the book pause, and the speaker moved away from under the pointer.
- "The voice stopped" is said by the pill, too, and every banner about the voice has "Try again".

## Tried in Chrome with the mock
Everything above with keys and mouse, web and desktop; both audio elements watched all the time: never two voices. Light and dark, 1100 × 760 and 720 × 540, there also with letters of 200 %: nothing cut, nothing outside the panel.
Not tried: the real window of the app, a real voice, Windows, a screen reader, a phone's browser.
