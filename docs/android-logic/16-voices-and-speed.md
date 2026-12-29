# 16 · Voices and speed, pauses and words

Status: **decided**.

## 1. Goal

Let the user hear and pick one of the 28 English voices and a speed from 0.75× to 2×, change them while listening without
a break in the reading; and how long it is quiet between sentences (§3.6). All of it is the same for every book. Default voice
`af_heart` ("Heart").

## 2. User flow

1. Player sheet → **Voice** / "Heart · US · female" ⌄ → six rows (the current voice first, then the other five of its group)
   + "All 28 voices" → the full list grouped "American English · female / male", "British English · female / male".
2. Each row: a radio, the name, and a 48 dp **sample** button ("Hear Bella"). Tap the sample → it plays the sample line in
   that voice. Tap the row → every book is now read in that voice.
3. **Speed:** the player sheet's control (− and +, and six known speeds), the long-press scrubber (pill, Listen view), or the
   Listen view's Speed sheet.
4. Settings → Default voice and Speed are the same settings as in the player.
5. Export picks its own voice (default: the listening voice; picking another changes only the export) and speed (default 1×), file 10.

## 3. Rules & logic

### 3.1 Voices

- From `list_voices()` (the engine's voices + the default id). Names and groups come from the core (`VoiceRecord { id,
  name, language: EnUs|EnGb, gender }`); the row subtitle is "{US|UK} · {female|male}" in the pill sheet and "{American |
  British} English · {female | male}" in lists.
- Order inside a group: as the core lists them. The current voice is marked (radio on, `accentContainer` row).
- **One voice for all books (user 2026-12-22):** the last one picked, in the player or in Settings (`defaultVoice`), also after a
  restart. `voice.<docId>` of earlier versions is ignored.
- Applying a voice while playing: the sentence that is heard goes on to its end in the old voice, the next one comes in the new
  one (file 09 §3.2); read-ahead re-plans for the new voice; the old voice's queued jobs are cancelled (`stop_read_ahead`). While
  paused nothing starts.
- A saved voice id that the engine doesn't have (`VoiceUnknown`, e.g. a model change) → Heart is used,
  without an error; the saved choice stays and is used again once a model has it.

### 3.2 Samples

- **One fixed sample sentence, the same for every voice and all models** (user 2026-10-24), invented by us (first brief
  §10): **"This is how I sound when I read your books aloud."** Only the voice changes, so voices compare fairly.
- `speak_voice_sample(voiceId)` (core C16), priority Now. **Made on demand, then cached on disk** under
  `cacheDir/lectrice/samples/<engineId>/<voiceId>.v1.wav`: the first tap waits about 1–2 s (spinner; plus the engine load
  if it isn't loaded), every later tap plays at once, also after a restart. If Android clears the cache, the next tap makes
  it again.
- **Why on demand and not all 28 after the download:** making them all costs 40–60 s of full CPU on a green phone (minutes
  on a red one) right when the user wants to start, for voices most people never try, and Android may clear them anyway.
  The default voice's sample is made on S4 (file 01 §3.7), so it is always instant.
- Played by a separate small player (not the MediaSession). **One voice at a time: the heard book waits while a sample plays, and
  goes on after it.** It waits only from the moment the sample is ready; while that is made, it reads on.
  - It goes on **however the sample ends:** played, failed, followed by another one that fails, the voice list closed, the
    screen or the app left. The sample itself ends when the list, the screen or the app is left.
  - It doesn't go on if it was paused before the sample, or if somebody pressed play or pause, or moved in it, meanwhile. During a
    phone call it goes on after the call.
  - Play anywhere, also on the lock screen, ends the sample.
  - While it waits it counts as listened to: a book that is opened meanwhile is only shown, the small player says "Paused", and
    the question before its removal says that the voice stops. The sleep timer stands still.
- While a sample is being made: the button shows the 16 dp spinner; while playing: a 3-bar equaliser in `accent`; a tap plays it
  from its beginning.
- **To hear the pauses** (Settings → Pauses, file 11 §3.3) the sample is a title and three sentences, invented by us, in the voice that
  reads now, with the pauses of the row that was pressed, by the same rule as a book. **A second press ends it,** also while it is being
  made. Its sentences are kept on disk once, without pauses, so the other two rows play at once.
- **Nothing more is made of a sample that nobody waits for:** when another one is asked for, the sheet is closed or the screen left, the
  core drops what isn't made yet. The sentence that the voice is just making comes to its end.
- Without a model there is no list and no sample (see §4).

### 3.3 Speed

- From **0.75× to 2× in steps of 0.05** (stored as percent 75…200): − and + go one step; 0.75×, 1×, 1.25×, 1.5×, 1.75× and 2× are
  one tap away.
- Applied at once with `setPlaybackParameters` (pitch kept, ExoPlayer's Sonic). Audio stays 1× in the cache; the new speed
  goes into the next `SpeakArgs.rate`, so read-ahead and the cache window scale (file 08).
- **One speed for all books:** the last one that was set, in the player or in Settings, also after a restart and for a book that
  takes over.
- Shown: pill status at ≥ 400 dp ("· 1.5×"), the player sheet's speed control, the Listen view's Speed button.
- TalkBack: "Speed, 1.5 times" on every control.

### 3.4 Defaults (Settings)

- Default voice: the grouped list with samples (same component), `af_heart` until changed.
- Speed: 1× until changed ("1× · for all books").

### 3.5 Another voice model ("Use this", file 11 §3.2)

**It doesn't stop the reading.** The sentence that is heard ends in the old voice. Then it is silent ("Preparing audio…") while the
new model loads and makes the next sentence, and that one comes in the new voice.

- The new model is loaded only after the sentence that the old one is just making: a phone has no room for two. Who waits for that
  sentence hears it, still in the old voice.
- The change waits for nobody: also when a sentence was asked for just at "Use this", the ones after it come in the new voice, and the
  new model is loaded only once.
- **Paused:** nothing starts. A sentence that was begun stays in the old voice; one that nobody has heard comes in the new one.
- During a call, a takeover, a jump, a note or a sample the change goes on beside them and holds nothing up. A book that plays from
  its audiobook file notices nothing, and no model is loaded for it.
- **Pairing or forgetting a computer** (file 24) builds the engine anew in the same way, after the sentence that is being made, and with the
  same model. Nobody hears it.
- The new model lacks the chosen voice: Heart (§3.1).
- **A second model that is downloaded or imported** isn't used by itself, and nobody hears of it: the one in use stays loaded.
- **How fast a model is on this phone** is measured while it speaks, and kept for this model only. What was measured with the old one
  ends with the change. The new one has a number again after about ten sentences; until then the voice cards, the time of an export
  and the offer to prepare chapters go by what was measured with it earlier, else by the usual number for such a phone, and the
  slow-phone tip (file 12 §3.3) waits.

**The new model can't be loaded:** the voice goes on with the one before. That one is loaded again and is the chosen one in Settings
again, and a message on any screen says so (file 25 §3.6):

- "{new model} couldn’t be loaded. Lectrice goes on with {old model}."
- "There isn’t enough free memory for {new model}. Lectrice goes on with {old model}." In this case the old one never left, so there
  is no silence.
- Only if the old one was deleted, or can't be loaded either, the voice stops (file 12 §3.1). There is no way back either for a
  model that was in use already and can't be loaded after a long pause.

### 3.6 Pauses

**How long it is quiet between what is read:** Short, Natural or Long. **Natural until changed,** one setting for all books (Settings →
Listening → Pauses, file 11 §3.3).

Quiet that is heard from the last word to the next one, at 1×. It gets shorter with the speed, as the speech does:

| What comes next | Short | Natural | Long |
|---|---|---|---|
| the next sentence of the same paragraph, or of the next list item | 0.15 s | 0.4 s | 0.65 s |
| another paragraph; the end of a list, a cue, a caption, a footnote | 0.15 s | 0.7 s | 1.05 s |
| a title, or the text after one | 0.15 s | 0.85 s | 1.1 s |
| nothing: the last sentence that is read | none | none | none |
| (inside a sentence) a comma | a fifth of what the voice makes | as the voice makes it, at most 0.2 s | at most 0.4 s |

- "Next" is the next sentence that is **really read**: what is read aloud (code, tables, footnotes) decides.
- **Short sounds as version 0.2 did.** With Natural a technical book gets 10 to 14 % longer, with Long 18 to 24 %.
- **The core makes the pause,** as silence at the end of a sentence, when it gives the clip out. 0.15 s of the quiet are in the clips
  themselves; the rest is the added pause (`pause_ms`). The phone's player plays its clips without a gap, so the core has nothing to take
  off for it, as it does for the computer. The numbers and the rule stand in `shared-cases/pauses.json`; the phone has them only for the
  time that is left (README §4.7).
- **The pause belongs to the sentence before it.** While it lasts, that sentence stays marked in the text and on the lock screen (file 09
  §3.2). After a jump there is none.
- **A change counts from the next sentence on.** The one that is heard goes on to its end, with the pause it came with. Nothing is
  spoken again for it: the clips in the cache have no pauses in them, so also the ones of version 0.2 fit (only their commas stay short).
  A Play after a change in a pause is a try, so it doesn't step back (file 13 §3.1).
- **A book that plays from its audiobook file** has the pauses that the file was made with, whatever is set.
- **An export** gets the pauses that are set when it starts, and keeps them (file 10 §3.2).

### 3.7 Words that are read differently

Some things aren't read as they are written, but as people say them: "Henry VIII" as "Henry the Eighth", "$3.5 million" as "3.5 million
dollars". The core does it with a list that comes with the app, **"Words from Lectrice"**. All entries are on at first; each can be
switched off, for all books (file 11 §3.4).

| Entry | Written → read |
|---|---|
| Titles before a name | Dr. Smith → Doctor Smith |
| Kings, queens and popes | Henry VIII → Henry the Eighth |
| Numbered chapters and parts | Chapter IV → Chapter 4 · World War I → World War One |
| Amounts of money | $3.5 million → 3.5 million dollars |
| Saints and streets | St. Paul → Saint Paul · Baker St., London → Baker Street, London |
| Short forms before a number | No. 5 → Number 5 · Fig. 3 → Figure 3 |
| Less than and greater than | n < 10 → n less than 10 |
| Versus | vs. → versus |
| Approximately | approx. → approximately |

- The list, its order and its words come from the core, and a later version can have more entries. The rules look at one sentence and leave
  it alone when in doubt ("With Henry I went home").
- **What is shown never changes,** and neither do finding, places, percent and the time that is left: they go by the text of the book.
- **A switch counts from the next sentence on,** in every book, as other pauses do (§3.6). Most sentences come from the cache again; only
  those that are read differently now are made anew, once. Switched back, the old clip is there again.
- "Prepare this chapter" goes on with the words it was started with. An export that isn't finished keeps them, too (file 10 §3.2).
- The app's own sentences (the voice samples, "Code example.") are never changed.
- **The user's own words** will be a list of their own above this one, never mixed with it. **Not built.**

## 4. States

| State | Shown |
|---|---|
| No model | expanding the Voice row shows "Voices appear after the voice download." + "Download" (→ S2) |
| Loading the list | at most one engine call; the rows come from cache after the first load |
| Sample failing | the button is the speaker again, nothing is said; the book goes on. If no voice can be loaded at all, the banner says so (file 12 §3.1) |
| Another model loads | the pill, the Listen view and the small player: "Preparing audio…" |
| Offline | no difference |

## 5. Edge cases

- **A model with other voices:** the three models of today have the same ones. The list follows the loaded engine; a missing voice
  falls back (§3.1).
- **British voices use the US lexicon** in v1 (web spec §10); they sound a little American on some words (known).
- **Speed change during "Preparing audio…":** applied when audio starts.
- **Rapid voice switching:** each switch cancels the previous voice's queued read-ahead; at most one wasted sentence per
  switch.

## 6. Where it lives

| Piece | Module |
|---|---|
| `VoiceList` (grouped, with samples), `SpeedControl`, `SpeedScrubber` | `core:designsystem` |
| `VoiceRepository` (`voices()`, `sample(id)`) | `core:model` / `core:data` |
| Voice and speed of all books | `SettingsStore` |
| The pauses' numbers, for the time that is left: `PauseStyle`, `PauseKind` | `core:model` |
| The list of words: `CorrectionRepository`; its changes reach the player | `core:model` / `core:data` |
| Sample player | `core:playback` (`VoiceSamples`, separate from the session); what the book waits for: `Waits` |
| The model in use, another one, the way back | `core:data` (`EngineHost`) |
| Core | `list_voices`, `speak_voice_sample` (C16; with pauses: C53), `list_corrections`, `switch_correction` (C56) |

## 7. Data and persistence

DataStore: the voice, the speed in percent, the pauses, the voice model in use; one value each, for all books.
Samples: `cacheDir/lectrice/samples/<engineId>/<voiceId>.v1.wav`, the four sentences for the pauses `<voiceId>.pauses-<number>.v1.wav`
beside it (core C16, C29); shown under Android's "Cache".

## 8. Decisions and open questions

| Decision | By | When |
|---|---|---|
| Default voice `af_heart`, 28 English voices | user | 2026-10-21 |
| ~~Speeds 0.75–2× in six steps~~ → in steps of 0.05, the six as shortcuts | user | 2026-12-23 |
| ~~Per-book speed; Settings sets the default for new books~~ → one speed for all books | user | 2026-12-23 |
| The voice picked last is used for every book (was: per book) | user | 2026-12-22 |
| Sample pauses the book and resumes after, however it ends | Opus | 2026-10-24 / 2026-12-25 |
| Another voice model doesn't stop the reading; one that can't be loaded gives way to the one before | Opus (spec of 2026-12-25 §1.2) | 2026-12-25 |
| One fixed sample sentence for every voice and model | user | 2026-10-24 |
| Samples made on demand and cached on disk (not all after the download) | Opus | 2026-10-24 |
| Pauses: Short, Natural, Long; Natural for everybody at first, its length chosen by ear | user (design option A) | 2026-12-25 / 26 |
| The core makes the pause as silence in the clip, no timer in the player | Opus (spec of 2026-12-25 §3.3) | 2026-12-25 |
| The common corrections are a list that everybody can see and switch, apart from the user's own words | user | 2026-12-25 |

## 9. Done when

- [ ] Picking Bella while playing: the sentence ends in the old voice, the next one is Bella's; the next book uses Bella, too.
- [ ] Each sample plays its own voice; the book resumes after, also when the list is closed or the sample fails.
- [ ] "Use this" while a sentence is read: nothing is cut or said twice, then "Preparing audio…", then the new voice.
- [ ] A model that can't be loaded: the old voice goes on, Settings shows the old model in use, and the message says so.
- [ ] Speed changes are instant; the next plan log line shows the new rate.
- [ ] The voice, the speed and the pauses survive a restart.
- [ ] By ear, at 1× and 2×, also with the screen off: it is quiet for longer after a paragraph than after a sentence, and around a title
      for longest; Short sounds as version 0.2 did.
- [ ] Other pauses while a book is read: the sentence that is heard isn't cut and isn't said twice; the next pause is the new one.
- [ ] The phone counts with the numbers and the kinds of `shared-cases/pauses.json`, and every case of `time-left.json` passes.
- [ ] A sample of the pauses: the second press ends it, also while it is being made, and the book goes on.
- [ ] An entry of the list is switched while a book is read: the running sentence isn't cut, a later one is read the new way, and the page
      shows the same text as before.

## 10. Design screens

R4, R5, E1v, S4 (sample card), R1s, R13s.
