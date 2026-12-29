# 09 · Background playback, lock screen and media controls

Status: **decided** (the Samsung Now Bar is UNVERIFIED until tested on the S26 Ultra).

## 1. Goal

Keep reading aloud with the screen off or the app in the background, controllable from the notification, the lock screen
(and Samsung's Now Bar), Bluetooth, earbuds and headsets. The system card shows **the sentence being read** (a setting can
show the section title instead). Next/previous everywhere means the next/previous **sentence**. All of this is always about the
**heard book** (file 25 §1), whichever book or screen is open in the app.

## 2. User flow

1. Press play in the reader. A media notification appears; on the lock screen the media card (N2) or the Now Bar (N2s)
   shows the current sentence (one line, cut with "…") and "Ch. 7 · The Long Book".
2. Lock the phone: audio continues. Play/pause, previous and next work from the card, the shade, earbuds and Bluetooth.
3. A phone call or another app's audio pauses Lectrice; it resumes after a short interruption if it was playing.
   Unplugging headphones pauses.
4. Tap the notification → the app comes to the front as it was left. If another screen is open there, the heard book is one press
   away, in the small player.
5. After the app was killed, "play" on the system media controls (or a headset button) resumes the book that was played last, at
   its saved place.

## 3. Rules & logic

### 3.1 Pieces (spec §7.1)

- `PlaybackService : MediaSessionService` with one `ExoPlayer` and one `MediaSession`. Manifest
  `foregroundServiceType="mediaPlayback"`; permissions `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PLAYBACK`, `WAKE_LOCK`
  (and `POST_NOTIFICATIONS`, file 17).
- ExoPlayer: `AudioAttributes(USAGE_MEDIA, AUDIO_CONTENT_TYPE_SPEECH)`, `handleAudioFocus = true` (speech content **pauses**
  instead of ducking), `setHandleAudioBecomingNoisy(true)`, `setWakeMode(C.WAKE_MODE_LOCAL)`.
- The player belongs to the app's process, not to a screen: `Media3PlaybackController` implements `PlaybackController`
  (`core:model`), so no screen sees Media3. The service starts with the first Play. The media session gets a view of the same
  player in which Play, Pause and Previous follow the app's own rules.

### 3.2 The playlist window (spec §7.2)

- One `MediaItem` per playable sentence or cue: `mediaId = "<docId>:<sentenceId>"`, `uri =
  lectrice://sentence/<docId>/<sentenceId>`.
- The source order is `playback_order(docId, readSkipped)` (core), held in memory as an `IntArray`.
- **Window of 200 items** around the current one (50 before, 150 after). When **fewer than 50** remain ahead, append the
  next 200 and drop the oldest beyond 50 behind. A jump outside the window **rebuilds** it around the target
  (`setMediaItems(items, startIndex, 0)`).
- Another voice, another voice model, other pauses, a switched word or another choice of what is read aloud keeps the item that plays and
  makes only the others new: the sentence that is heard goes on to its end, the next one comes with what was chosen.
- `onMediaItemTransition` → sentence id → `PlaybackState.currentSentenceId` → the reader's highlight, the Listen view, the
  position save (file 13).
- **The pause after a sentence is the end of its item** (file 16 §3.6): the sentence stays marked, and its words stay on the lock screen,
  until the next one begins.
- At the end of the window and of the book: `STATE_ENDED` → status Finished; position = the last playable sentence. A book whose saved
  place is that sentence comes back as Finished, and Play begins it (file 05 §5).

### 3.3 Metadata per item (v2 brief §2)

| Field | Setting "Sentence on the lock screen" **on** (default) | **off** |
|---|---|---|
| `title` (`DISPLAY_TITLE`) | the sentence text (cue items: "Code example." / "Table."), whitespace collapsed, cut to **120 chars** + "…" (the system shows ~35–40 anyway) | the current section title (file 07 §3.3 Listen view line 2) |
| `artist` | `Ch. 7 · The Long Book` (file 07 §3.3) | the book title |
| `albumTitle` | the book title (cars may show it) | the book title |
| `artworkUri` | **not built:** one shared URI for the book's cover tile (file 02 §3.4). The card has no picture | same |

- Metadata is set when items are built; changing the setting rebuilds the window's metadata
  (`replaceMediaItems`, playback not interrupted).
- A book that is renamed has its new name on the card at once, without a break in the sound.
- Per-sentence title changes happen every ~5 s, well under the notification rate limit (each sentence is already an item).
- **Media items carry book text: Media3 `EventLogger` is never enabled in release builds** (README §4.6).

### 3.4 Commands and buttons

| Control | Action |
|---|---|
| Play / pause (card, shade, headset single press, Bluetooth) | play / pause the heard book, by the same rules as the app's own button. Pause also takes back a book that is about to take over (file 25 §3.2). Play while a book is only being opened plays the heard one |
| Next (card, headset double press, Bluetooth next) | **next sentence** (`seekToNextMediaItem`) |
| Previous (card, headset triple press, Bluetooth previous) | **previous sentence**, strictly: it never restarts the current one, also past the part of the book that the player holds. Only the first sentence of the book starts again |
| Seek bar | removed: the session drops `COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM` (per-sentence seeking means nothing). Whether One UI then hides the bar is UNVERIFIED; book-level seeking is in the player sheet |
| Stop, from wherever (a headset's or a car's stop key, Android's media control, the card swiped away) | a pause by all the rules of a pause, also while it reads; the service and its card go at once, the place is saved, the small player stays. The next Play brings service and card back. **Not every phone tells the app of a swipe:** Android 12 only hides the card (seen on the S10+, and so in Android's source); then the rules of a pause with the app closed do the rest (file 08 §3.3) |
| Swipe the app away while nothing is read (paused, or waiting for a note) | everything ends at once: the service with its card, a book on its way, the way back to another one, the small player; the engine is unloaded after 3 seconds (file 08 §3.3). So it is however long the pause has lasted: later Android tells the service nothing of the swipe and ends the process, and takes the card away with the service (§4). Beside an export or an import, which go on, their service passes the swipe on. While the book plays, or a call interrupts it, it goes on |

Media3's default notification and button layout are used (no custom layout in v1).

### 3.5 The DataSource (spec §7.3)

`SentenceDataSource : BaseDataSource(isNetwork = false)`:

1. `open(dataSpec)`: parse the URI; read the voice, the speed, the pauses and what is read aloud from the player's parameters (file 16);
   load the chosen voice model if it isn't loaded; call the core's `speak_sentence`; keep the bytes; return their length.
2. `read()` copies from the array; `close()` drops it.

Under `ProgressiveMediaSource.Factory(SentenceDataSource.Factory(...))`; the default WAV extractor reads it.

**When a sentence can't be heard.** One rule for the phone and the computer; the cases stand in `shared-cases/audio-errors.json`.
Each cure is tried once for a sentence:

| What failed | The player does |
|---|---|
| The sentence can't be made (`SpeechSynthesisFailed` and every error without a row of its own), or its sound can't be opened | asks for it once more; then **leaves it out**, as if it had been heard to its end, with the message "One sentence couldn’t be read. It was left out." (file 25 §3.6) |
| The same, for the **third sentence in a row** | stops |
| The voice can't be loaded (`SpeechEngineUnavailable`) | stops at once |
| No voice model (`ModelMissing`) | stops at once; the pill offers the download |
| **The phone's sound output** doesn't work | stops at once; nothing is left out, the next sentence would fail, too |
| The sentence isn't in the book any more (`SentenceNotFound`) | reads the book again and goes on at the place that the core has now; then as in the first row |
| The voice isn't in the model (`VoiceUnknown`) | goes on in the default voice, keeps the saved choice (file 16); if that one is missing, too, stops |
| The audiobook file can't be read (file 23 §3.7) | stops at once |

- **Stopped** means: paused at this sentence, with the reason (what the user sees: file 12 §3.1). Play or "Try again" asks for the
  same sentence again. The reason stays until the reading goes on.
- Both counts begin anew when the user presses Play or goes to another sentence, and the row also when a sentence was heard to its
  end.
- **While nobody listens** (paused, also for a note) an error does nothing: no sentence is left out, and Play asks again.
- A sentence that is left out counts for the sleep timer and for the end of the book like one that was heard.

### 3.6 Speed

`player.setPlaybackParameters(PlaybackParameters(rate))` (Sonic inside ExoPlayer, pitch kept). Audio is always made at 1×;
`rate` also goes into `SpeakArgs` to size read-ahead (file 08).

### 3.7 Audio focus and noisy events

- Permanent focus loss (another player starts) → pause; Lectrice doesn't resume by itself.
- Transient loss (a call, a navigation prompt) → pause; resume on gain **if** it was playing (Media3 default). After a long call
  it starts a sentence or two earlier. All the time the book counts as listened to: a book that is opened meanwhile is only shown.
- **Nothing is read into a call.** A book that takes over, another audio source or another voice model comes in during the call and
  speaks after it. The end of a note or a voice sample during a call starts nothing before the call is over.
- "Can duck" loss → pause (speech; Media3 does this for `CONTENT_TYPE_SPEECH`).
- Headphones unplugged / Bluetooth disconnected → pause (`becomingNoisy`).
- A permanent loss and an unplugged headset also take back a book that is on its way (file 25 §3.2): it doesn't start on the
  loudspeaker. A sound that was lost before doesn't: "Listen to" is pressed after that, and takes the sound back, as Play does.

### 3.8 One book at a time

- The player holds one document, the heard book; the session shows nothing else. Which one that is: file 25 §3.1. Opening another
  book while one is listened to doesn't touch the player.
- **A takeover has no pause in it.** The old book is on the card and plays until the new one is loaded. Then its place is saved, and
  the card shows the new book, "playing", also in the moment until its first sentence is made. The service goes on, and Android
  isn't asked for the sound again.
- Going to another screen changes nothing.

### 3.9 Process death and resumption

- `MediaSession.Callback.onPlaybackResumption` (Media3) rebuilds the window from the last played document's saved position,
  so the system's media "play" (Android 13+ media resumption, headsets) continues the last book; one that was read to its end begins
  again. The voice, the speed and the pauses come from DataStore.
- When Android brings the app's screens back, the same book comes back, too, **paused**, if it had been played (file 25 §3.7). Both
  ways use the same function: whichever comes second finds the book of the first. It never takes the place of a book that is there.
- The last played document id is stored in DataStore `lastPlayedDocumentId` on every accepted Play and with "Go back". It is
  emptied when that book is deleted for good.
- No book was played, or it is gone: nothing is resumed.
- Android doesn't start the service again by itself after the process has ended: nothing would be read in it.

### 3.10 Notification tap

It brings the app to the front, as it was left: the same screen, also the Listen view. It doesn't open the heard book.

### 3.11 The Now Bar (Samsung One UI 7+)

Fed by the same MediaSession (title/artist/buttons); no Samsung-specific code. UNVERIFIED that our app shows there;
checked on the S26 Ultra in M3 (N2s, N2se). The S10+ (One UI 4.1) shows the classic card (N2).

## 4. States

| State | Notification / lock screen |
|---|---|
| Playing | card with pause; title = sentence |
| Paused | card with play; it stays until it is swiped away (§3.4) or the app is ended, also by Android for lack of memory, and its Play goes on, also when a headset alone has begun the reading. When the user has set the app to "Restricted" in Android's battery settings, Android takes the card away some minutes after the pause. After that a headset's Play key and the app itself lead back to the place. The card belongs to the service also outside of the foreground (`MediaCard`; Media3 alone would leave it behind), and one of an earlier run goes when the app is opened. The service leaves the foreground **a minute** after the pause (Android 12 and 12L: **10 minutes**, as there only the card's button and media keys may bring it back from outside the app. The S10+ also lets the lock screen's Play do it, but Android's own source doesn't, and an app can't ask before it is refused) |
| Preparing / catching up | card shows the item as playing (Media3 shows buffering as playing); no special text |
| Finished | card with play; the title stays the last sentence |
| The voice has stopped | paused card; the reason is in the app (file 12 §3.1) |
| Another book is only shown in the app | the card of the heard book, unchanged |
| The heard book was removed | the card goes |
| Notifications denied (API 33+) | the media card on the lock screen and in the shade still appears if media notifications are exempt (UNVERIFIED; file 17); otherwise only in-app controls |

## 5. Edge cases

- **Screen off for a whole chapter:** the wake lock keeps synthesis going; read-ahead stays ahead (spike M-i).
- **Doze / Samsung app sleeping:** a foreground `mediaPlayback` service is exempt while playing. Some time after a
  pause it leaves the foreground (§4), and Android may end the app then (normal; §3.9 brings the book back).
- **Bluetooth car display:** shows title/artist (maybe the album); next = next sentence.
- **Very long sentence title:** cut to 120 chars before it reaches the system.
- **Read-code toggled from the lock screen:** not possible; only in the app.
- **App updated while playing:** the process restarts; playback stops; media resumption can continue it.
- **Two quick "next" presses on a headset:** each is a sentence; the window handles it.
- **The book is a cue-only stretch** (several code blocks in a row): each cue is an item; titles "Code example.".

## 6. Where it lives

| Piece | Module |
|---|---|
| `PlaybackService`, `SentencePlayer` (the session's view of the player), ExoPlayer setup, `SentenceDataSource`, playlist window, metadata builder, `Media3PlaybackController` | `core:playback` |
| A book on its way, the one that gave way, what the reading waits for: `Opening`, `GaveWay`, `Waits` · what a failed sentence means: `PlaybackErrorPolicy` | `core:playback` |
| `PlaybackController`, `PlaybackState` | `core:model` |
| Core | `playback_order`, `speak_sentence`, `save_position`, `stop_read_ahead` (C13) |

## 7. Data and persistence

DataStore: `lastPlayedDocumentId`, `lockScreenSentence` (default true). Position: file 13. Nothing else.

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Lock-screen / Bluetooth next = next sentence | user | 2026-10-23 |
| The sentence is the media title, on by default with a setting for the section title | approved v2 design | 2026-10-23 |
| No seek bar on system surfaces | approved design (first brief Q7) | 2026-10-23 |
| Strict previous (never restart the current sentence) | Opus | 2026-10-24 |
| ~~Opening another book pauses the playing one~~ → the book that is listened to reads on (file 25) | user | 2026-12-25 |
| ~~The service stops after 10 min paused~~ → it leaves the foreground soon after a pause (times in §4), and the card stays | Opus | 2026-12-29 |
| A stop from outside the app is a pause for everybody, and ends service and card | Opus | 2026-12-29 |
| Skip a sentence after a failed retry, stop after 3 in a row; since 2026-12-26 one rule with the computer, and no skipping when the sound output fails | Opus | 2026-10-24 / 2026-12-25 |
| A tap on the notification leaves the screen as it was | Opus | 2026-12-26 |

## 9. Done when

- [ ] A whole chapter plays with the screen off on both phones, controlled from earbuds (spec M3 line).
- [ ] Lock-screen card: title = the current sentence (one line), artist = "Ch. 7 · …"; with the setting off: section title
      + book.
- [ ] Next/previous from the card, a headset and Bluetooth step exactly one sentence.
- [ ] A phone call pauses and resumes; unplugging pauses.
- [ ] A book that takes over, another source or another voice model during a call: nothing is heard before the call is over.
- [ ] Every case of `shared-cases/audio-errors.json` passes.
- [ ] The card shows the heard book while another one is open in the app, and changes with a takeover without going away.
- [ ] Pause, Home, swipe the app away: at once, and again after 3 minutes (on Android 12: 13). No card is left, and a headset's Play key
      continues the last book at its place. While an export is made: the same, and the export goes on.
- [ ] Pause, Home, wait 3 minutes: the card is there, also after a headset's next key, and its Play goes on.
- [ ] In the pause after a sentence the card still has that sentence.
- [ ] The last book was read to its end, then the app was ended: Play on a headset begins the book again.
- [ ] Release builds: no `EventLogger`, and logcat has no sentence text (grep test over a 10-minute session).
- [ ] Now Bar checked on the S26 Ultra; result written in the M3 progress report.

## 10. Design screens

N1, N2, N2s, N2se, N2L (file 06), R10 / R10b (file 17).
