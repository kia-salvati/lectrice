//! Read-ahead (spec §4): after every audio request, queue the next sentences at read-ahead priority and
//! keep the cache window around the listener. There is one listener, so there is one plan: a new position, rate,
//! `readSkipped`, read-ahead length or choice of corrections re-plans and cancels the queued jobs the new plan doesn't need, and when the
//! listener goes on in another book or voice, the queued jobs of the one they left are dropped.
//! The shell can stop it (per document or everywhere); only the next planning request starts it again.
//! While a helper computer makes a document's audio, only the sentences that it refused for good are made here, at the same time and in the same way.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use lectrice_domain::{
    AppError, AppResult, AudioCache, AudioEncoder, AudioKey, AudioRetention, Corrections, Document, DocumentId, DocumentReader, ErrorName, PauseStyle,
    ReadAloud, Sentence, spoken_form,
};
use tracing::{info, warn};

use super::read_ahead_plan::{ReadAheadInput, plan_read_ahead, ready_ahead};
use super::words::SpokenWords;
use super::worker::{CancelHandle, SpeechOutcome, SpeechPriority, SpeechWorker};
use crate::sync::lock;
use crate::units::SECONDS_PER_MINUTE;

const NAME: &str = "ReadAhead";
/// What the shell may set while running (spec 19, C14); the phone's governor uses 2.
const RUNTIME_MINUTES: std::ops::RangeInclusive<u32> = 1..=60;

#[derive(Debug, Clone, Copy)]
pub struct ReadAheadSettings {
    pub read_ahead_minutes: u32,
    pub keep_minutes_per_document: u32,
}

impl ReadAheadSettings {
    /// The cache window must be this much larger than the read-ahead. The plan estimates audio length from
    /// the text (B5 measured real audio 6 % longer), and a window smaller than the real audio ahead would
    /// delete the farthest clips and make them again on every request (review L3).
    pub const MIN_KEEP_TO_READ_AHEAD_RATIO: f64 = 1.5;

    pub fn keeps_enough(&self) -> bool {
        f64::from(self.keep_minutes_per_document) >= f64::from(self.read_ahead_minutes) * Self::MIN_KEEP_TO_READ_AHEAD_RATIO
    }
}

/// Where the listener is: the sentence just requested, at what speed, with which order.
#[derive(Debug, Clone, Copy)]
pub struct ListenerPosition<'a> {
    pub document: &'a Document,
    /// The requested sentence's key (document, cleaner version, engine, voice, sentence, and its words when corrections changed them).
    pub key: &'a AudioKey,
    pub rate: f32,
    pub read_aloud: ReadAloud,
    /// The ones in use, for the sentences to come.
    pub corrections: &'a Corrections,
}

impl ListenerPosition<'_> {
    pub(super) fn words_of(&self, sentence: &Sentence) -> SpokenWords {
        SpokenWords::of(sentence, self.key, self.corrections)
    }
}

/// What one call did, for the log and the tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReadAheadOutcome {
    pub planned: usize,
    pub queued: usize,
    /// Planned sentences whose job from the previous plan is still queued or running.
    pub kept: usize,
    pub cached: usize,
    pub cancelled: usize,
    pub unchanged: bool,
    /// A helper makes the document's audio: only what it refused was planned.
    pub paused: bool,
}

pub struct ReadAheadDeps {
    pub worker: Arc<SpeechWorker>,
    /// Checked before a clip is stored, so a removed document gets no new clips.
    pub reader: Arc<dyn DocumentReader>,
    pub cache: Arc<dyn AudioCache>,
    pub retention: Arc<dyn AudioRetention>,
    pub encoder: Arc<dyn AudioEncoder>,
}

pub struct ReadAhead {
    worker: Arc<SpeechWorker>,
    reader: Arc<dyn DocumentReader>,
    cache: Arc<dyn AudioCache>,
    retention: Arc<dyn AudioRetention>,
    encoder: Arc<dyn AudioEncoder>,
    read_ahead_minutes: AtomicU32,
    keep_minutes_per_document: u32,
    plans: Arc<Plans>,
}

#[derive(Default)]
struct Plans {
    state: Mutex<PlansState>,
}

impl Plans {
    /// Callbacks and cancels never panic under this lock, so a poisoned lock still holds consistent plans.
    fn lock(&self) -> MutexGuard<'_, PlansState> {
        lock(&self.state)
    }
}

#[derive(Default)]
struct PlansState {
    active: Option<ActivePlan>,
    /// The documents whose audio a helper computer makes, each with the sentences that it won't make.
    helped: HashMap<DocumentId, HashSet<AudioKey>>,
    last_token: u64,
}

impl PlansState {
    fn next_token(&mut self) -> u64 {
        self.last_token += 1;
        self.last_token
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Anchor {
    key: AudioKey,
    rate: f32,
    read_aloud: ReadAloud,
    corrections: Corrections,
    minutes: u32,
    is_helped: bool,
}

struct ActivePlan {
    anchor: Anchor,
    jobs: HashMap<AudioKey, QueuedJob>,
    /// Planned, but the helper makes them unless it refuses.
    left_to_helper: HashMap<AudioKey, SpokenWords>,
}

struct QueuedJob {
    /// Lets a finished job's callback remove only its own entry, not a newer job for the same clip.
    token: u64,
    cancel: CancelHandle,
}

fn check_keeps_enough(settings: ReadAheadSettings) -> AppResult<()> {
    if settings.keeps_enough() {
        return Ok(());
    }
    let detail = format!(
        "keep_minutes_per_document {} must be at least {} x read_ahead_minutes {}",
        settings.keep_minutes_per_document,
        ReadAheadSettings::MIN_KEEP_TO_READ_AHEAD_RATIO,
        settings.read_ahead_minutes
    );
    Err(AppError::new(ErrorName::RequestInvalid).with_detail(detail))
}

impl ReadAhead {
    pub fn new(deps: ReadAheadDeps, settings: ReadAheadSettings) -> AppResult<Self> {
        check_keeps_enough(settings)?;
        let ReadAheadDeps { worker, reader, cache, retention, encoder } = deps;
        Ok(Self {
            worker,
            reader,
            cache,
            retention,
            encoder,
            read_ahead_minutes: AtomicU32::new(settings.read_ahead_minutes),
            keep_minutes_per_document: settings.keep_minutes_per_document,
            plans: Arc::default(),
        })
    }

    /// Trims the cache around the listener, then (re-)plans and queues the read-ahead. Never fails the
    /// caller: errors are logged, because playback of the requested sentence doesn't depend on them.
    pub fn follow(&self, position: ListenerPosition<'_>) -> ReadAheadOutcome {
        self.trim_cache(&position);
        self.plan(&position)
    }

    /// While a helper computer makes this document's audio, the local read-ahead plans only what the helper `refused` for good, and what is
    /// queued, for it or for the book before, is withdrawn (the clip being made is still cached). Returns how many jobs were cancelled.
    pub fn pause_for_helper(&self, document_id: &DocumentId, refused: HashSet<AudioKey>) -> usize {
        let newly = self.plans.lock().helped.insert(document_id.clone(), refused).is_none();
        let cancelled = self.stop_all();
        if newly {
            info!(service = NAME, doc_id = %document_id, cancelled, "read-ahead paused for the helper");
        }
        cancelled
    }

    /// The helper won't make this sentence: it is made here, now if the listener is near enough, else as soon as they are.
    pub fn helper_refused(&self, key: &AudioKey) {
        let mut state = self.plans.lock();
        let Some(refused) = state.helped.get_mut(&key.document_id) else { return };
        refused.insert(key.clone());
        let token = state.next_token();
        let Some(active) = state.active.as_mut() else { return };
        let Some(words) = active.left_to_helper.remove(key) else { return };
        if self.retention.contains(key).unwrap_or(false) {
            return;
        }
        active.jobs.insert(key.clone(), QueuedJob { token, cancel: self.queue(&words, token) });
        info!(service = NAME, doc_id = %key.document_id, sentence_id = key.sentence_id.0, "read-ahead makes a sentence the helper refused");
    }

    /// Plans again from the next request on, with whatever minutes the shell set for the link's loss.
    pub fn resume(&self, document_id: &DocumentId) -> bool {
        let resumed = self.plans.lock().helped.remove(document_id).is_some();
        if resumed {
            info!(service = NAME, doc_id = %document_id, "read-ahead resumed");
        }
        resumed
    }

    pub fn is_paused(&self, document_id: &DocumentId) -> bool {
        self.plans.lock().helped.contains_key(document_id)
    }

    /// Used from the next planning request on; a shorter read-ahead then cancels the queued jobs past it.
    pub fn set_read_ahead_minutes(&self, minutes: u32) -> AppResult<()> {
        if !RUNTIME_MINUTES.contains(&minutes) {
            return Err(AppError::new(ErrorName::RequestInvalid).with_detail(format!("read-ahead minutes {minutes} must be in {RUNTIME_MINUTES:?}")));
        }
        check_keeps_enough(ReadAheadSettings { read_ahead_minutes: minutes, keep_minutes_per_document: self.keep_minutes_per_document })?;
        self.read_ahead_minutes.store(minutes, Ordering::SeqCst);
        Ok(())
    }

    fn read_ahead_minutes(&self) -> u32 {
        self.read_ahead_minutes.load(Ordering::SeqCst)
    }

    /// Cancels the queued read-ahead of one document and forgets its plan. A clip being made finishes and is cached.
    /// Returns how many jobs were cancelled.
    pub fn stop(&self, document_id: &DocumentId) -> usize {
        self.stop_if(|anchor| anchor.key.document_id == *document_id)
    }

    pub fn stop_all(&self) -> usize {
        self.stop_if(|_| true)
    }

    fn stop_if(&self, matches: impl Fn(&Anchor) -> bool) -> usize {
        let stopped = self.plans.lock().active.take_if(|plan| matches(&plan.anchor));
        stopped.map_or(0, |plan| plan.jobs.values().filter(|job| job.cancel.cancel_if_queued()).count())
    }

    /// Estimated 1x listening time of the cached sentences right after the position, in playback order (from the cache index).
    pub fn ready_ahead_ms(&self, position: ListenerPosition<'_>, pauses: PauseStyle) -> u32 {
        let ListenerPosition { document, key, read_aloud, corrections, .. } = position;
        let is_cached = |sentence: &Sentence| self.retention.contains(&key.saying(&spoken_form(sentence, corrections))).unwrap_or(false);
        u32::try_from(ready_ahead(document, key.sentence_id, read_aloud, is_cached).ms(pauses)).unwrap_or(u32::MAX)
    }

    fn trim_cache(&self, position: &ListenerPosition<'_>) {
        let key = position.key;
        let keep_seconds = f64::from(self.keep_minutes_per_document) * SECONDS_PER_MINUTE * f64::from(position.rate);
        match self.retention.retain_around(key, keep_seconds) {
            Ok(eviction) if eviction.evicted_clips() > 0 => info!(
                service = NAME,
                doc_id = %key.document_id,
                voice_id = %key.voice_id,
                sentence_id = key.sentence_id.0,
                keep_seconds,
                window_clips = eviction.window_clips,
                cap_clips = eviction.cap_clips,
                freed_bytes = eviction.freed_bytes,
                kept_seconds = eviction.kept_seconds,
                cache_bytes = eviction.cache_bytes,
                "audio cache evicted"
            ),
            Ok(_) => {}
            Err(error) => warn!(service = NAME, doc_id = %key.document_id, error = %error, "audio cache eviction failed"),
        }
    }

    fn plan(&self, position: &ListenerPosition<'_>) -> ReadAheadOutcome {
        let key = position.key;
        let minutes = self.read_ahead_minutes();

        let mut state = self.plans.lock();
        let is_helped = state.helped.contains_key(&key.document_id);
        let anchor =
            Anchor { key: key.clone(), rate: position.rate, read_aloud: position.read_aloud, corrections: position.corrections.clone(), minutes, is_helped };
        if state.active.as_ref().is_some_and(|active| active.anchor == anchor) {
            return ReadAheadOutcome { unchanged: true, paused: is_helped, ..ReadAheadOutcome::default() };
        }

        let input = ReadAheadInput { document: position.document, from: key.sentence_id, rate: position.rate, read_aloud: position.read_aloud, minutes };
        let plan = plan_read_ahead(input);
        let refused = state.helped.get(&key.document_id);
        let (planned, left_to_helper): (Vec<SpokenWords>, Vec<SpokenWords>) =
            plan.sentences.iter().map(|sentence| position.words_of(sentence)).partition(|words| refused.is_none_or(|refused| refused.contains(&words.key)));
        let wanted: HashSet<&AudioKey> = planned.iter().map(|words| &words.key).collect();
        let mut outcome = ReadAheadOutcome { planned: planned.len(), paused: is_helped, ..ReadAheadOutcome::default() };

        let (mut jobs, cancelled) = state.active.take().map_or_else(|| (HashMap::new(), 0), |previous| carry_over(previous, &wanted));
        outcome.cancelled = cancelled;

        for words in &planned {
            if jobs.contains_key(&words.key) {
                outcome.kept += 1;
                continue;
            }
            match self.retention.contains(&words.key) {
                Ok(true) => {
                    outcome.cached += 1;
                    continue;
                }
                Ok(false) => {}
                Err(error) => {
                    warn!(service = NAME, doc_id = %key.document_id, sentence_id = words.key.sentence_id.0, error = %error, "audio cache lookup failed")
                }
            }
            let token = state.next_token();
            let cancel = self.queue(words, token);
            jobs.insert(words.key.clone(), QueuedJob { token, cancel });
            outcome.queued += 1;
        }

        let left_to_helper = left_to_helper.into_iter().map(|words| (words.key.clone(), words)).collect();
        state.active = Some(ActivePlan { anchor, jobs, left_to_helper });
        drop(state);
        if is_helped && outcome.planned == 0 {
            return outcome;
        }

        info!(
            service = NAME,
            doc_id = %key.document_id,
            voice_id = %key.voice_id,
            sentence_id = key.sentence_id.0,
            rate = position.rate,
            read_aloud = ?position.read_aloud,
            planned = outcome.planned,
            planned_seconds = plan.estimated_seconds,
            queued = outcome.queued,
            kept = outcome.kept,
            cached = outcome.cached,
            cancelled = outcome.cancelled,
            "read-ahead planned"
        );
        outcome
    }

    /// Submits one read-ahead job; its callback (on the worker thread) encodes and caches the audio.
    fn queue(&self, words: &SpokenWords, token: u64) -> CancelHandle {
        let store = ClipStore { reader: self.reader.clone(), cache: self.cache.clone(), encoder: self.encoder.clone() };
        let plans = self.plans.clone();
        let key = words.key.clone();
        self.worker.submit_with(words.job(SpeechPriority::ReadAhead), move |outcome| {
            store.store(&key, outcome);
            forget_job(&plans, &key, token);
        })
    }
}

struct ClipStore {
    reader: Arc<dyn DocumentReader>,
    cache: Arc<dyn AudioCache>,
    encoder: Arc<dyn AudioEncoder>,
}

impl ClipStore {
    /// A document removed while its clip was being made gets no clip.
    fn store(&self, key: &AudioKey, outcome: SpeechOutcome) {
        let listed = self.reader.find_summary(&key.document_id).map(|summary| summary.is_some());
        if matches!(listed, Ok(false)) {
            info!(service = NAME, doc_id = %key.document_id, sentence_id = key.sentence_id.0, "read-ahead audio dropped, the document is gone");
            return;
        }
        let stored =
            outcome.and_then(|audio| self.encoder.encode(&audio)).and_then(|bytes| self.cache.put_if_absent(key, &bytes).map(|stored| (bytes.len(), stored)));
        match stored {
            Ok((bytes, stored)) => {
                info!(service = NAME, doc_id = %key.document_id, sentence_id = key.sentence_id.0, voice_id = %key.voice_id, bytes, stored, "read-ahead audio cached")
            }
            Err(error) => warn!(service = NAME, doc_id = %key.document_id, sentence_id = key.sentence_id.0, error = %error, "read-ahead audio failed"),
        }
    }
}

/// Same book, cleaner version, engine and voice: a sentence has the same audio.
pub(super) fn same_scope(own: &AudioKey, key: &AudioKey) -> bool {
    own.document_id == key.document_id && own.cleaner_version == key.cleaner_version && own.engine_id == key.engine_id && own.voice_id == key.voice_id
}

/// Keeps the previous plan's jobs that the new plan still wants and cancels the rest (all of them when the listener
/// went on in another book or voice, and those whose words a correction changes now); returns the kept jobs and how many were
/// cancelled. A job that is already running only loses its result when cancelled.
fn carry_over(previous: ActivePlan, wanted: &HashSet<&AudioKey>) -> (HashMap<AudioKey, QueuedJob>, usize) {
    let mut kept = HashMap::new();
    let mut cancelled = 0;
    for (key, job) in previous.jobs {
        if wanted.contains(&key) {
            kept.insert(key, job);
        } else if job.cancel.cancel() {
            cancelled += 1;
        }
    }
    (kept, cancelled)
}

fn forget_job(plans: &Plans, key: &AudioKey, token: u64) {
    let mut state = plans.lock();
    if let Some(active) = state.active.as_mut()
        && active.jobs.get(key).is_some_and(|job| job.token == token)
    {
        active.jobs.remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::fakes::{CountingEncoder, GatedEngine, ListedReader, MemoryCache};
    use crate::speech::read_ahead_plan::CHARS_PER_SECOND;
    use lectrice_domain::{Block, BlockKind, CorrectionChoices, SentenceId, VoiceId};
    use std::time::{Duration, Instant};

    const WAIT_LIMIT: Duration = Duration::from_secs(5);

    /// Each sentence is one second of estimated audio at 1x, and begins with its number.
    fn document(sentences: u32) -> Document {
        let tail = "a".repeat(CHARS_PER_SECOND as usize - 5) + ".";
        let blocks = (0..sentences)
            .map(|id| Block {
                id,
                kind: BlockKind::Paragraph,
                level: None,
                page_index: 1,
                spoken: true,
                text: None,
                sentences: vec![Sentence { id: SentenceId(id), text: format!("{id:04}{tail}"), page_index: 1, speech_text: None }],
                cue: None,
                image: None,
            })
            .collect();
        Document {
            id: DocumentId::parse(&format!("{:064x}", 1)).unwrap(),
            title: "T".into(),
            source_file_name: "t.pdf".into(),
            page_count: 1,
            cleaner_version: 1,
            pages: Vec::new(),
            toc: Vec::new(),
            blocks,
        }
    }

    fn key(document: &Document, sentence: u32, voice: &str) -> AudioKey {
        AudioKey {
            document_id: document.id.clone(),
            cleaner_version: document.cleaner_version,
            engine_id: "fake-engine".into(),
            voice_id: VoiceId::new(voice),
            sentence_id: SentenceId(sentence),
            correction: None,
        }
    }

    struct Setup {
        engine: Arc<GatedEngine>,
        cache: Arc<MemoryCache>,
        reader: Arc<ListedReader>,
        worker: Arc<SpeechWorker>,
        read_ahead: ReadAhead,
    }

    /// The engine blocks on `gate`, so jobs queued behind it stay queued until `release`.
    fn setup(gate: &str, read_ahead_minutes: u32) -> Setup {
        let engine = Arc::new(GatedEngine::new(gate));
        let cache = Arc::new(MemoryCache::default());
        let reader = Arc::new(ListedReader::default());
        let worker = Arc::new(SpeechWorker::start(engine.clone()).unwrap());
        let settings = ReadAheadSettings { read_ahead_minutes, keep_minutes_per_document: 60 };
        let deps = ReadAheadDeps {
            worker: worker.clone(),
            reader: reader.clone(),
            cache: cache.clone(),
            retention: cache.clone(),
            encoder: Arc::new(CountingEncoder),
        };
        let read_ahead = ReadAhead::new(deps, settings).unwrap();
        Setup { engine, cache, reader, worker, read_ahead }
    }

    fn follow(setup: &Setup, document: &Document, sentence: u32, rate: f32) -> ReadAheadOutcome {
        follow_with(setup, document, sentence, rate, &Corrections::default())
    }

    fn follow_with(setup: &Setup, document: &Document, sentence: u32, rate: f32, corrections: &Corrections) -> ReadAheadOutcome {
        let key = key(document, sentence, "af_heart");
        setup.read_ahead.follow(ListenerPosition { document, key: &key, rate, read_aloud: ReadAloud::default(), corrections })
    }

    fn wait_for_puts(cache: &MemoryCache, puts: usize) {
        let started = Instant::now();
        while cache.puts() < puts {
            assert!(started.elapsed() < WAIT_LIMIT, "expected {puts} cached clips, got {}", cache.puts());
            std::thread::yield_now();
        }
    }

    fn spoken_ids(engine: &GatedEngine) -> Vec<u32> {
        engine.spoken().iter().map(|text| text[..4].parse().unwrap()).collect()
    }

    #[test]
    fn the_plan_is_queued_encoded_and_cached() {
        let book = document(200);
        let setup = setup("never", 1);

        let outcome = follow(&setup, &book, 0, 1.0);

        assert_eq!((outcome.planned, outcome.queued, outcome.cancelled), (60, 60, 0));
        wait_for_puts(&setup.cache, 60);
        assert_eq!(spoken_ids(&setup.engine), (1..=60).collect::<Vec<_>>());
    }

    #[test]
    fn at_2x_twice_as_much_is_queued() {
        let book = document(400);
        let setup = setup("never", 1);

        assert_eq!(follow(&setup, &book, 0, 2.0).queued, 120);
    }

    #[test]
    fn cached_sentences_are_skipped() {
        let book = document(200);
        let setup = setup("never", 1);
        for sentence in [1, 2, 5] {
            setup.cache.put(&key(&book, sentence, "af_heart"), b"x").unwrap();
        }

        let outcome = follow(&setup, &book, 0, 1.0);

        assert_eq!((outcome.planned, outcome.cached, outcome.queued), (60, 3, 57));
        wait_for_puts(&setup.cache, 60);
        assert!(!spoken_ids(&setup.engine).iter().any(|id| [1, 2, 5].contains(id)));
    }

    #[test]
    fn the_same_request_again_does_not_re_plan() {
        let book = document(200);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);

        follow(&setup, &book, 0, 1.0);
        let again = follow(&setup, &book, 0, 1.0);

        assert!(again.unchanged);
        setup.engine.release();
    }

    #[test]
    fn a_jump_cancels_the_stale_queued_jobs() {
        let book = document(400);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        follow(&setup, &book, 0, 1.0);
        setup.engine.wait_until_blocked();

        let jumped = follow(&setup, &book, 300, 1.0);

        // Sentence 1 is already running: it can't be stopped, only its result is dropped. The other 59 never run.
        assert_eq!((jumped.cancelled, jumped.queued), (60, 60));
        setup.engine.release();
        wait_for_puts(&setup.cache, 60);
        let spoken = spoken_ids(&setup.engine);
        assert_eq!(spoken[0], 1);
        assert_eq!(spoken[1..], (301..=360).collect::<Vec<_>>());
        assert!(!setup.cache.keys().iter().any(|key| key.sentence_id.0 < 300));
    }

    #[test]
    fn a_small_step_keeps_the_overlap_and_a_speed_change_re_plans() {
        let book = document(400);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        follow(&setup, &book, 0, 1.0);
        setup.engine.wait_until_blocked();

        let stepped = follow(&setup, &book, 1, 1.0);
        assert_eq!((stepped.kept, stepped.queued, stepped.cancelled), (59, 1, 1));

        let faster = follow(&setup, &book, 1, 2.0);
        assert_eq!((faster.kept, faster.queued, faster.cancelled), (60, 60, 0));

        let slower = follow(&setup, &book, 1, 1.0);
        assert_eq!((slower.kept, slower.queued, slower.cancelled), (60, 0, 60));
        setup.engine.release();
    }

    #[test]
    fn a_switched_correction_makes_only_the_sentences_anew_that_it_changes() {
        let mut book = document(10);
        book.blocks[5].sentences[0].text = "Henry VIII.".into();
        let gate = book.blocks[1].sentences[0].text.clone();
        let setup = setup(&gate, 1);
        let on = Corrections::chosen(&CorrectionChoices::default());
        let off = Corrections::default();
        assert_eq!(follow_with(&setup, &book, 0, 1.0, &off).queued, 9);
        setup.engine.wait_until_blocked();

        let switched = follow_with(&setup, &book, 0, 1.0, &on);
        assert_eq!((switched.kept, switched.queued, switched.cancelled), (8, 1, 1));
        assert!(follow_with(&setup, &book, 0, 1.0, &on).unchanged);
        setup.engine.release();
        wait_for_puts(&setup.cache, 9);
        assert!(setup.engine.spoken().contains(&"Henry the Eighth.".to_string()) && !setup.engine.spoken().contains(&"Henry VIII.".to_string()));

        // What is ready is ready only in these words.
        let ready_ms = |corrections: &Corrections| {
            let key = key(&book, 0, "af_heart");
            let position = ListenerPosition { document: &book, key: &key, rate: 1.0, read_aloud: ReadAloud::default(), corrections };
            setup.read_ahead.ready_ahead_ms(position, PauseStyle::Short)
        };
        assert!(ready_ms(&off) < ready_ms(&on));
        let back = follow_with(&setup, &book, 0, 1.0, &off);
        assert_eq!((back.cached, back.queued), (8, 1));
    }

    /// There is one listener: what was planned for the voice or the book they left is not made any more.
    #[test]
    fn another_voice_or_another_book_drops_what_was_planned_before() {
        let book = document(400);
        let other_book = Document { id: DocumentId::parse(&format!("{:064x}", 2)).unwrap(), ..document(400) };
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        follow(&setup, &book, 0, 1.0);
        setup.engine.wait_until_blocked();

        let other_voice = key(&book, 100, "bm_lewis");
        let voice = setup.read_ahead.follow(ListenerPosition {
            document: &book,
            key: &other_voice,
            rate: 1.0,
            read_aloud: ReadAloud::default(),
            corrections: &Corrections::default(),
        });
        assert_eq!((voice.queued, voice.cancelled), (60, 60));

        let other = follow(&setup, &other_book, 200, 1.0);
        assert_eq!((other.queued, other.cancelled), (60, 60));

        setup.engine.release();
        wait_for_puts(&setup.cache, 60);
        assert_eq!(spoken_ids(&setup.engine)[1..], (201..=260).collect::<Vec<_>>(), "only the running sentence of the first book was made");
        let back = follow(&setup, &book, 0, 1.0);
        assert_eq!((back.unchanged, back.queued), (false, 60), "coming back plans again");
    }

    /// A stop withdraws the queued jobs of that document only; the clip being made is still cached.
    #[test]
    fn stopping_a_document_withdraws_its_queued_jobs_and_the_next_request_plans_again() {
        let book = document(400);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        follow(&setup, &book, 0, 1.0);
        setup.engine.wait_until_blocked();

        assert_eq!(setup.read_ahead.stop(&book.id), 59, "the running job is left to finish");
        setup.engine.release();
        wait_for_puts(&setup.cache, 1);

        assert_eq!(spoken_ids(&setup.engine), [1]);
        let other = DocumentId::parse(&format!("{:064x}", 2)).unwrap();
        assert_eq!(setup.read_ahead.stop(&other), 0);
        let again = follow(&setup, &book, 0, 1.0);
        assert!(!again.unchanged);
        assert_eq!((again.cached, again.queued), (1, 59));
    }

    /// While a helper makes the audio, nothing is planned (the window is still kept); resuming plans again.
    #[test]
    fn a_paused_document_plans_nothing_until_resumed() {
        let book = document(400);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        follow(&setup, &book, 0, 1.0);
        setup.engine.wait_until_blocked();

        assert_eq!(setup.read_ahead.pause_for_helper(&book.id, HashSet::new()), 59, "queued jobs are withdrawn, the running one finishes");
        let paused = follow(&setup, &book, 5, 1.0);

        assert!(paused.paused);
        assert_eq!(paused.queued, 0);
        assert_eq!(setup.cache.retained().len(), 2, "the cache window still follows the listener");
        assert!(setup.read_ahead.resume(&book.id));
        assert!(!setup.read_ahead.resume(&book.id));
        let resumed = follow(&setup, &book, 5, 1.0);
        assert!(!resumed.paused);
        assert_eq!(resumed.queued, 60);
        setup.engine.release();
    }

    /// The computer makes the book the listener went to; this machine has nothing left to do for the one before.
    #[test]
    fn pausing_for_the_helper_also_drops_the_book_before() {
        let book = document(400);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        follow(&setup, &book, 0, 1.0);
        setup.engine.wait_until_blocked();

        let next = DocumentId::parse(&format!("{:064x}", 2)).unwrap();
        assert_eq!(setup.read_ahead.pause_for_helper(&next, HashSet::new()), 59);
        setup.engine.release();
    }

    #[test]
    fn stopping_everything_withdraws_the_queued_jobs() {
        let book = document(400);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        follow(&setup, &book, 0, 1.0);
        setup.engine.wait_until_blocked();

        assert_eq!(setup.read_ahead.stop_all(), 59);
        setup.engine.release();
        wait_for_puts(&setup.cache, 1);
        assert_eq!(spoken_ids(&setup.engine), [1]);
    }

    /// Minutes change at runtime within 1..=60 and the cache window; the next request uses them.
    #[test]
    fn read_ahead_minutes_change_at_runtime() {
        let book = document(400);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        for bad in [0, 41, 61] {
            assert_eq!(setup.read_ahead.set_read_ahead_minutes(bad).unwrap_err().primary(), ErrorName::RequestInvalid, "{bad}");
        }
        assert_eq!(follow(&setup, &book, 0, 1.0).planned, 60);
        setup.engine.wait_until_blocked();

        setup.read_ahead.set_read_ahead_minutes(2).unwrap();
        let longer = follow(&setup, &book, 0, 1.0);

        assert!(!longer.unchanged);
        assert_eq!((longer.planned, longer.kept, longer.queued), (120, 60, 60));
        setup.read_ahead.set_read_ahead_minutes(1).unwrap();
        let shorter = follow(&setup, &book, 0, 1.0);
        assert_eq!((shorter.kept, shorter.cancelled), (60, 60), "jobs past the shorter horizon go");
        setup.engine.release();
    }

    /// A clip made for a document that was removed meanwhile is not stored.
    #[test]
    fn a_removed_document_gets_no_new_clips() {
        let book = document(200);
        let setup = setup(&book.blocks[1].sentences[0].text, 1);
        follow(&setup, &book, 0, 1.0);
        setup.engine.wait_until_blocked();

        setup.reader.remove(&book.id);
        setup.read_ahead.stop(&book.id);
        setup.engine.release();

        setup.worker.wait_until_idle();
        assert_eq!(setup.engine.spoken().len(), 1, "the running job finished");
        assert_eq!(setup.cache.puts(), 0);
    }

    #[test]
    fn ready_ahead_reads_the_cache_index() {
        let book = document(10);
        let setup = setup("never", 0);
        for sentence in [1, 2] {
            setup.cache.put(&key(&book, sentence, "af_heart"), b"x").unwrap();
        }
        let position = key(&book, 0, "af_heart");

        let position = ListenerPosition { document: &book, key: &position, rate: 1.0, read_aloud: ReadAloud::default(), corrections: &Corrections::default() };
        let ready = setup.read_ahead.ready_ahead_ms(position, PauseStyle::Long);

        assert_eq!(ready, 2_000 + 2 * 900, "two seconds of speech and the pauses after two paragraphs");
    }

    #[test]
    fn concurrent_requests_leave_one_consistent_plan() {
        let book = Arc::new(document(2000));
        let setup = Arc::new(setup("never", 1));
        let threads: Vec<_> = (0..8)
            .map(|thread| {
                let (book, setup) = (book.clone(), setup.clone());
                std::thread::spawn(move || {
                    for step in 0..20 {
                        follow(&setup, &book, thread * 200 + step, 1.0);
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }

        let last = follow(&setup, &book, 1900, 1.0);
        assert_eq!(last.planned, 60);
        assert_eq!(last.kept + last.queued + last.cached, 60);
        let started = Instant::now();
        while setup.read_ahead.plans.lock().active.as_ref().is_some_and(|plan| !plan.jobs.is_empty()) {
            assert!(started.elapsed() < WAIT_LIMIT, "read-ahead jobs never finished");
            std::thread::yield_now();
        }
        let cached: HashSet<u32> = setup.cache.keys().iter().map(|key| key.sentence_id.0).collect();
        assert!((1901..=1960).all(|sentence| cached.contains(&sentence)));
    }
}
