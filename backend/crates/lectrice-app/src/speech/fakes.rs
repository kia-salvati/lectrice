//! Fakes for the speech tests: an engine that can be held on one text, an in-memory cache, a tiny encoder and a
//! helper computer the test drives by hand.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use lectrice_domain::{
    AppError, AppResult, Audio, AudioCache, AudioEncoder, AudioEviction, AudioKey, AudioRetention, CacheUsage, Document, DocumentBytes, DocumentCacheUsage,
    DocumentId, DocumentReader, DocumentSummary, ErrorName, HelperEngine, HelperEvent, HelperEvents, HelperItem, HelperState, ListOptions, Page, SentenceId,
    SpeechEngine, SpeechHelper, SpeechRequest, Timestamp, Voice, VoiceGender, VoiceId, VoiceLanguage, VoiceSampleCache, VoiceSampleKey,
};

/// The fake engine's front-end revision.
pub(crate) const REVISION: &str = "fake-rev-1";

/// A helper computer the test drives: it records what the app asks for, and the test sends its events.
#[derive(Default)]
pub(crate) struct FakeHelper {
    state: Mutex<Option<HelperState>>,
    events: Mutex<Option<Arc<dyn HelperEvents>>>,
    opened: Mutex<Option<HelperEngine>>,
    made: Mutex<Vec<HelperItem>>,
    cancels: AtomicUsize,
}

impl FakeHelper {
    /// Sends an event to the app (as the adapter's thread would); a state event also becomes this helper's state.
    pub fn emit(&self, event: HelperEvent) {
        if let HelperEvent::State(state) = &event {
            *self.state.lock().unwrap() = Some(state.clone());
        }
        let events = self.events.lock().unwrap().clone();
        if let Some(events) = events {
            events.on_event(event);
        }
    }

    pub fn connect(&self) {
        self.emit(HelperEvent::State(HelperState::Connected));
    }

    pub fn opened(&self) -> Option<HelperEngine> {
        self.opened.lock().unwrap().clone()
    }

    pub fn made(&self) -> Vec<HelperItem> {
        self.made.lock().unwrap().clone()
    }

    pub fn take_made(&self) -> Vec<HelperItem> {
        std::mem::take(&mut *self.made.lock().unwrap())
    }

    pub fn cancels(&self) -> usize {
        self.cancels.load(Ordering::SeqCst)
    }

    /// The clip the fake engine would make for `item`, sent back as the helper's.
    pub fn deliver(&self, item: &HelperItem) {
        let samples = vec![0.1; item.text.len() * SAMPLES_PER_CHAR];
        self.emit(HelperEvent::Clip { item_id: item.item_id, audio: Audio { samples, sample_rate: SAMPLE_RATE } });
    }
}

impl SpeechHelper for FakeHelper {
    fn state(&self) -> HelperState {
        self.state.lock().unwrap().clone().unwrap_or(HelperState::Off)
    }

    fn open(&self, engine: HelperEngine, events: Arc<dyn HelperEvents>) -> AppResult<()> {
        *self.opened.lock().unwrap() = Some(engine);
        *self.events.lock().unwrap() = Some(events);
        Ok(())
    }

    fn make(&self, items: Vec<HelperItem>) -> AppResult<()> {
        if !self.state().makes_clips() {
            return Err(AppError::new(ErrorName::HelperUnreachable));
        }
        self.made.lock().unwrap().extend(items);
        Ok(())
    }

    fn cancel_all(&self) -> AppResult<()> {
        self.cancels.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn close(&self) {
        *self.state.lock().unwrap() = Some(HelperState::Off);
    }
}

pub(crate) const ENGINE_ID: &str = "fake-engine";
pub(crate) const SAMPLE_RATE: u32 = 24_000;
const SAMPLES_PER_CHAR: usize = 100;
const BLOCKED_WAIT_LIMIT: Duration = Duration::from_secs(10);

pub(crate) fn key_for(sentence: u32) -> AudioKey {
    AudioKey {
        document_id: DocumentId::parse(&format!("{:064x}", 1)).unwrap(),
        cleaner_version: 1,
        engine_id: ENGINE_ID.to_string(),
        voice_id: VoiceId::new("af_heart"),
        sentence_id: SentenceId(sentence),
        correction: None,
    }
}

#[derive(Default)]
struct Gate {
    blocked: bool,
    released: bool,
}

/// Records every text it speaks. With a gate text, it blocks on that text until [`GatedEngine::release`].
/// Texts `s900` and `s901` fail and panic. A [`GatedEngine::cold`] one reports itself unloaded until it first speaks.
pub(crate) struct GatedEngine {
    gate_text: Option<String>,
    gate: Mutex<Gate>,
    changed: Condvar,
    spoken: Mutex<Vec<String>>,
    loaded: AtomicBool,
    failing: Mutex<HashMap<String, ErrorName>>,
}

impl GatedEngine {
    pub const FAILING: u32 = 900;
    pub const PANICKING: u32 = 901;

    pub fn new(gate_text: &str) -> Self {
        Self { gate_text: Some(gate_text.to_string()), ..Self::open() }
    }

    pub fn open() -> Self {
        Self {
            gate_text: None,
            gate: Mutex::default(),
            changed: Condvar::new(),
            spoken: Mutex::default(),
            loaded: AtomicBool::new(true),
            failing: Mutex::default(),
        }
    }

    /// From now on these texts fail with `name`, and all others work.
    pub fn fail_on(&self, texts: &[&str], name: ErrorName) {
        *self.failing.lock().unwrap() = texts.iter().map(|text| (text.to_string(), name)).collect();
    }

    pub fn cold() -> Self {
        Self { loaded: AtomicBool::new(false), ..Self::open() }
    }

    pub fn wait_until_blocked(&self) {
        let mut gate = self.gate.lock().unwrap();
        while !gate.blocked {
            let (next, timeout) = self.changed.wait_timeout(gate, BLOCKED_WAIT_LIMIT).unwrap();
            assert!(!timeout.timed_out(), "the engine was never asked for its gate text");
            gate = next;
        }
    }

    pub fn release(&self) {
        self.gate.lock().unwrap().released = true;
        self.changed.notify_all();
    }

    pub fn spoken(&self) -> Vec<String> {
        self.spoken.lock().unwrap().clone()
    }

    fn hold_if_gated(&self, text: &str) {
        if self.gate_text.as_deref() != Some(text) {
            return;
        }
        let mut gate = self.gate.lock().unwrap();
        gate.blocked = true;
        self.changed.notify_all();
        while !gate.released {
            gate = self.changed.wait(gate).unwrap();
        }
    }
}

impl SpeechEngine for GatedEngine {
    fn id(&self) -> &str {
        ENGINE_ID
    }

    fn voices(&self) -> Vec<Voice> {
        vec![
            Voice { id: VoiceId::new("af_heart"), name: "Heart".into(), language: VoiceLanguage::EnUs, gender: VoiceGender::Female },
            Voice { id: VoiceId::new("bm_lewis"), name: "Lewis".into(), language: VoiceLanguage::EnGb, gender: VoiceGender::Male },
        ]
    }

    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    fn revision(&self) -> &str {
        REVISION
    }

    fn is_loaded(&self) -> bool {
        self.loaded.load(Ordering::SeqCst)
    }

    fn synthesize(&self, request: SpeechRequest) -> AppResult<Audio> {
        self.loaded.store(true, Ordering::SeqCst);
        self.hold_if_gated(&request.text);
        if request.text == format!("s{}", Self::PANICKING) {
            panic!("fake engine panic");
        }
        if request.text == format!("s{}", Self::FAILING) {
            return Err(AppError::new(ErrorName::VoiceUnknown).with_detail("fake failure"));
        }
        if let Some(name) = self.failing.lock().unwrap().get(&request.text) {
            return Err(AppError::new(*name).with_detail("fake failure on order"));
        }
        self.spoken.lock().unwrap().push(request.text.clone());
        Ok(Audio { samples: vec![0.1; request.text.len() * SAMPLES_PER_CHAR], sample_rate: SAMPLE_RATE })
    }
}

/// Keeps no voice sample.
pub(crate) struct NoSamples;

impl VoiceSampleCache for NoSamples {
    fn get(&self, _key: &VoiceSampleKey) -> AppResult<Option<Vec<u8>>> {
        Ok(None)
    }

    fn put(&self, _key: &VoiceSampleKey, _bytes: &[u8]) -> AppResult<()> {
        Ok(())
    }
}

const MEMORY_CACHE_CAP_BYTES: u64 = 1 << 20;

/// Also records every `retain_around` call (it never evicts) and counts refreshes.
#[derive(Default)]
pub(crate) struct MemoryCache {
    clips: Mutex<HashMap<AudioKey, Vec<u8>>>,
    puts: AtomicUsize,
    refreshes: AtomicUsize,
    retained: Mutex<Vec<(AudioKey, f64)>>,
    pins: Mutex<Vec<(DocumentId, u32, u32)>>,
}

impl MemoryCache {
    pub fn puts(&self) -> usize {
        self.puts.load(Ordering::SeqCst)
    }

    pub fn refreshes(&self) -> usize {
        self.refreshes.load(Ordering::SeqCst)
    }

    pub fn keys(&self) -> Vec<AudioKey> {
        self.clips.lock().unwrap().keys().cloned().collect()
    }

    pub fn retained(&self) -> Vec<(AudioKey, f64)> {
        self.retained.lock().unwrap().clone()
    }

    pub fn pins(&self) -> Vec<(DocumentId, u32, u32)> {
        self.pins.lock().unwrap().clone()
    }
}

impl AudioRetention for MemoryCache {
    fn contains(&self, key: &AudioKey) -> AppResult<bool> {
        Ok(self.clips.lock().unwrap().contains_key(key))
    }

    fn retain_around(&self, position: &AudioKey, keep_seconds: f64) -> AppResult<AudioEviction> {
        self.retained.lock().unwrap().push((position.clone(), keep_seconds));
        Ok(AudioEviction::default())
    }

    fn usage(&self) -> AppResult<CacheUsage> {
        let clips = self.clips.lock().unwrap();
        let mut documents: HashMap<DocumentId, DocumentCacheUsage> = HashMap::new();
        for (key, bytes) in clips.iter() {
            let usage =
                documents.entry(key.document_id.clone()).or_insert_with(|| DocumentCacheUsage { document_id: key.document_id.clone(), bytes: 0, clips: 0 });
            usage.bytes += bytes.len() as u64;
            usage.clips += 1;
        }
        let bytes = clips.values().map(|clip| clip.len() as u64).sum();
        Ok(CacheUsage { bytes, clips: clips.len(), cap_bytes: MEMORY_CACHE_CAP_BYTES, documents: documents.into_values().collect() })
    }

    fn clear(&self) -> AppResult<AudioEviction> {
        let mut clips = self.clips.lock().unwrap();
        let eviction = AudioEviction { cap_clips: clips.len(), freed_bytes: clips.values().map(|clip| clip.len() as u64).sum(), ..AudioEviction::default() };
        clips.clear();
        Ok(eviction)
    }

    fn remove_document(&self, id: &DocumentId) -> AppResult<AudioEviction> {
        let mut clips = self.clips.lock().unwrap();
        let before = clips.len();
        clips.retain(|key, _| key.document_id != *id);
        Ok(AudioEviction { cap_clips: before - clips.len(), ..AudioEviction::default() })
    }

    fn refresh(&self) -> AppResult<()> {
        self.refreshes.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn pin(&self, scope: &AudioKey, from: SentenceId, to: SentenceId) -> AppResult<()> {
        let mut pins = self.pins.lock().unwrap();
        pins.retain(|(document_id, _, _)| *document_id != scope.document_id);
        pins.push((scope.document_id.clone(), from.0, to.0));
        Ok(())
    }

    fn unpin(&self, document_id: &DocumentId) -> AppResult<()> {
        self.pins.lock().unwrap().retain(|(id, _, _)| id != document_id);
        Ok(())
    }
}

impl AudioCache for MemoryCache {
    fn get(&self, key: &AudioKey) -> AppResult<Option<Vec<u8>>> {
        Ok(self.clips.lock().unwrap().get(key).cloned())
    }

    fn put(&self, key: &AudioKey, bytes: &[u8]) -> AppResult<()> {
        self.puts.fetch_add(1, Ordering::SeqCst);
        self.clips.lock().unwrap().insert(key.clone(), bytes.to_vec());
        Ok(())
    }
}

/// Lists every document until it is removed; holds no documents itself (the read-ahead only asks for summaries).
#[derive(Default)]
pub(crate) struct ListedReader {
    removed: Mutex<HashSet<DocumentId>>,
}

impl ListedReader {
    pub fn remove(&self, id: &DocumentId) {
        self.removed.lock().unwrap().insert(id.clone());
    }
}

impl DocumentReader for ListedReader {
    fn find(&self, _id: &DocumentId) -> AppResult<Option<Document>> {
        Ok(None)
    }

    fn find_summary(&self, id: &DocumentId) -> AppResult<Option<DocumentSummary>> {
        if self.removed.lock().unwrap().contains(id) {
            return Ok(None);
        }
        let at = Timestamp::UNIX_EPOCH;
        Ok(Some(DocumentSummary {
            id: id.clone(),
            title: "T".into(),
            pdf_title: "T".into(),
            source_file_name: "t.pdf".into(),
            page_count: 1,
            sentence_count: 0,
            cleaner_version: 1,
            added_at: at,
            last_opened_at: at,
            last_sentence_id: None,
            listened_at: None,
            reading: None,
        }))
    }

    fn find_original_pdf(&self, _id: &DocumentId) -> AppResult<Option<Vec<u8>>> {
        Ok(None)
    }

    fn list_named(&self, options: ListOptions, _is_meant: &dyn Fn(&str, &str) -> bool) -> AppResult<Page<DocumentSummary>> {
        Ok(Page { items: Vec::new(), total: 0, limit: options.limit_or_default(), offset: 0 })
    }

    fn list_removed(&self) -> AppResult<Vec<DocumentId>> {
        Ok(self.removed.lock().unwrap().iter().cloned().collect())
    }

    fn library_usage(&self) -> AppResult<Vec<DocumentBytes>> {
        Ok(Vec::new())
    }
}

/// Encodes audio as `"<sample rate>:<sample count>"`.
pub(crate) struct CountingEncoder;

impl AudioEncoder for CountingEncoder {
    fn mime_type(&self) -> &str {
        "audio/test"
    }

    fn encode(&self, audio: &Audio) -> AppResult<Vec<u8>> {
        Ok(format!("{}:{}", audio.sample_rate, audio.samples.len()).into_bytes())
    }
}
