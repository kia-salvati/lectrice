# Pauses, "Words from Lectrice", what exports say (package W6b, page 0.6.0)

Spec: `docs/2026-12-25-player-page-pauses-spec.md` §3, R11.9, R11.13; contract §1, §2, §4, §6, §7. It goes on from `player-panel.md`.

## Pauses
- `pausesSetting` (`lectrice.pauses`, natural at first), in the backup as `pauses`. Everything that says "time left" follows it through `usePauses()`.
- Each request for a sentence sends `pauses` and `gap`. The gap stands in `utils/clipGap.ts`, one number for each system: 80 ms in WebKitGTK (55 to 125 in recordings), 0 elsewhere. It is the change of the clip alone, without the 150 ms of quiet inside the clips. **Windows is to be measured; put the number there.**
- The answer's `x-pause-ms` belongs to the clip and is counted at 1×. The sleep timer's fade ends with the last word; whether a sentence is the last one is reckoned to the end of the clip, as the pause counts as heard time. No header (an old core), or nonsense in it: 0.
- **A buffer of clips has one sound** (`ClipSound`: voice, what is read aloud, pauses, corrections). Another sound is another buffer: the old one withdraws its requests, clips that wait are asked for again, the one in the element is read to its end.
  A change of voice always did that; what is read aloud does it now, too, since another sentence may follow.
- The speed is not part of it. The gap takes a larger part of the pause at a higher speed, so in WebKitGTK up to two clips after a change of speed can have a pause that is about 0.1 s off.
- "Hear it": `useVoiceSample().toggle(voiceId, pauses)`. Another step while it is heard begins the sample anew with it (`hear`). A change of the pauses is a trial of the sound, so Play makes no step back after it.

## Words from Lectrice (`hooks/corrections.ts`)
- The list lives outside React, because the player has to know when words change: `version` goes up as soon as the server has a switch, after a restore, and when a list that is read again differs.
- A switch shows at once. For each entry one request is under way at a time, and the last press counts. If the server refuses, the switch goes back with the reason below it, and the list is read again.
- `LectriceWords` draws it: Settings → Words (desktop), "Pauses and words…" in the ⋯ panel (web). It has its own heading, so that the reader's own list can stand above it. An unknown `kind` is a rule, which says "For example".
- What a screen reader hears only ("is read as") is placed absolutely. It needs a positioned parent inside the scrolling box, else the settings scroll into nothing.

## Exports
- `pauses` goes along with a start. The core keeps the setting of an unfinished one.
- Paused with `user` and an error: the panel says why, and on the desktop a message tells it on every screen. `engineSwitch`: paused, "It goes on by itself when there is a voice again", in the web version, too. There, Pause by a person is not offered, but a paused export now has "Continue".
- `sentencesLeftOut`: "1 sentence could not be read." in the finished export and in its message.
- Mock: `?mock=exportStuck`, `exportNoVoice`, `exportLeftOut`; `diskFull` refuses a switch.

## Tried
In Chrome with the mock (web and desktop with a stand-in for the shell), keys only, light and dark, 720 × 540 with letters of 200 %. With the real core and voice in Chrome: other pauses and a switch in the middle of a sentence, 30 quick presses, the three samples; the list without a voice model, kept after a reload.
Not tried: the real window with WebKitGTK, how long the quiet is there, the real shell with a backup, Windows, a screen reader (only the names and descriptions it gets).
