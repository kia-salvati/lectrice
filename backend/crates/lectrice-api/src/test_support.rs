//! The app wired for route tests: real storage, cache and WAV encoder in a temp dir, fake PDF reading,
//! cleaning, splitting and voice, so no model or pdfium is needed.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode, header};
use http_body_util::BodyExt;
use lectrice_app::exports::ExportSettings;
use lectrice_app::services::{Adapters, Settings, assemble};
use lectrice_domain::{
    AppError, AppResult, Audio, AudioExporter, BlockKind, BoundingBox, Cancellation, ChapterMark, CleanedBlock, CleanedDocument, Deadline, DocumentCleaner,
    EncodedImage, ErrorName, ExportId, ExportPart, ExportTarget, ExportWriter, ExportedFile, FigureRegion, ImageFormat, ImageId, OriginalPdf, OutlineItem,
    PdfContent, PdfFigureSource, PdfPageSource, PdfTextSource, SentenceSplitter, SpeechEngine, SpeechRequest, TextSpan, Voice, VoiceGender, VoiceId,
    VoiceLanguage,
};
use lectrice_infra::{
    FsAudioCache, FsCorrectionStore, FsDocumentRepository, FsExportRecordStore, FsVoiceSampleCache, FsWaitingPlaces, Sha256ContentHasher, SonicTimeStretch,
    SystemClock, WavDecoder, WavEncoder,
};
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;

use crate::app::build_app;
use crate::running::RunningRequests;
use crate::state::AppState;
use lectrice_app::speech::ReadAheadSettings;

pub const UPLOAD_MAX_BYTES: usize = 4096;
pub const PDF_BYTES: &[u8] = b"%PDF-1.7 a small fake book";
/// The fake PDF reader finds no text in a PDF that contains this marker.
pub const NO_TEXT_PDF_BYTES: &[u8] = b"%PDF-1.7 NOTEXT scanned pages";
/// Reading a PDF that contains this marker only ends when it is cancelled.
pub const ENDLESS_PDF_BYTES: &[u8] = b"%PDF-1.7 ENDLESS book";
pub const DEFAULT_VOICE: &str = "af_heart";
const TEST_ORIGIN: &str = "http://localhost:5173";
const BOUNDARY: &str = "lectrice-test-boundary";
const ENDLESS_MARKER: &[u8] = b"ENDLESS";
const NO_TEXT_MARKER: &[u8] = b"NOTEXT";
const FAKE_SAMPLE_RATE: u32 = 24_000;
const FAKE_SAMPLES_PER_CHAR: usize = 240;
const AUDIO_CACHE_MAX_BYTES: u64 = 64 * 1024 * 1024;
const NO_READ_AHEAD: ReadAheadSettings = ReadAheadSettings { read_ahead_minutes: 0, keep_minutes_per_document: 60 };
/// The spec defaults (§11).
pub const SPEC_READ_AHEAD: ReadAheadSettings = ReadAheadSettings { read_ahead_minutes: 10, keep_minutes_per_document: 60 };

/// Sentence ids of the fake book (see [`FakeCleaner`]).
pub mod sentences {
    pub const HEADING: u32 = 0;
    pub const FIRST: u32 = 1;
    pub const SECOND: u32 = 2;
    pub const ONLY_URL: u32 = 3;
    pub const CODE_CUE: u32 = 5;
    pub const COUNT: u32 = 6;
}

struct FakePdfSource;

impl PdfTextSource for FakePdfSource {
    fn read_runs(&self, pdf: &[u8], cancellation: &Cancellation) -> AppResult<PdfContent> {
        let has = |marker: &[u8]| pdf.windows(marker.len()).any(|window| window == marker);
        while has(ENDLESS_MARKER) {
            cancellation.check()?;
            std::thread::sleep(Duration::from_millis(5));
        }
        if has(NO_TEXT_MARKER) {
            return Err(AppError::new(ErrorName::PdfNoText));
        }
        Ok(PdfContent::default())
    }
}

pub const IMAGE_BYTES: &[u8] = b"\x89PNG fake figure";

impl PdfFigureSource for FakePdfSource {
    fn render_figures(
        &self,
        _pdf: &[u8],
        regions: &[FigureRegion],
        _start: &mut dyn FnMut() -> AppResult<Deadline>,
        _cancellation: &Cancellation,
        store: &mut dyn FnMut(usize, EncodedImage) -> AppResult<()>,
    ) -> AppResult<Vec<usize>> {
        let image = EncodedImage { id: ImageId::from_digest(&[7; 32], ImageFormat::Png), width: 30, height: 20, bytes: IMAGE_BYTES.to_vec() };
        (0..regions.len()).try_for_each(|index| store(index, image.clone()))?;
        Ok(Vec::new())
    }
}

/// Drawing this page of the fake book only ends when it is cancelled.
pub const ENDLESS_PAGE: &str = "2";

/// A page is the text "page 1 at 1440".
impl PdfPageSource for FakePdfSource {
    fn render_page(
        &self,
        open_pdf: &dyn Fn() -> AppResult<OriginalPdf>,
        page_index: u32,
        max_side: u32,
        cancellation: &Cancellation,
    ) -> AppResult<EncodedImage> {
        open_pdf()?;
        while page_index.to_string() == ENDLESS_PAGE {
            cancellation.check()?;
            std::thread::sleep(Duration::from_millis(5));
        }
        let bytes = format!("page {page_index} at {max_side}").into_bytes();
        Ok(EncodedImage { id: ImageId::from_digest(&[8; 32], ImageFormat::Png), width: 30, height: 20, bytes })
    }
}

/// A figure: no text, so no sentence ids.
fn figure() -> CleanedBlock {
    let bbox = BoundingBox { left: 0.0, bottom: 0.0, right: 30.0, top: 20.0 };
    CleanedBlock { figure: Some(FigureRegion { pdf_page: 1, bbox, quarter_turns: 0, column_share: 0.5 }), ..block(BlockKind::Figure, Vec::new()) }
}

/// A figure, a heading, a two-sentence paragraph, a URL-only paragraph (speech text "") and a code block with its cue.
struct FakeCleaner;

fn span(text: &str, spoken: bool) -> TextSpan {
    TextSpan { text: text.to_string(), page_index: 1, spoken }
}

fn block(kind: BlockKind, spans: Vec<TextSpan>) -> CleanedBlock {
    CleanedBlock { kind, level: None, page_index: 1, spans, figure: None }
}

impl DocumentCleaner for FakeCleaner {
    fn version(&self) -> u32 {
        1
    }

    fn clean(&self, _content: PdfContent, _deadline: &Deadline, _cancellation: &Cancellation) -> AppResult<CleanedDocument> {
        Ok(CleanedDocument {
            title: Some("Fake Book".into()),
            page_count: 2,
            pages: Vec::new(),
            outline: vec![OutlineItem { title: "Intro".into(), level: 1, pdf_page: Some(1) }],
            blocks: vec![
                figure(),
                block(BlockKind::Heading, vec![span("Intro", true)]),
                block(BlockKind::Paragraph, vec![span("One. Two.", true)]),
                block(BlockKind::Paragraph, vec![span("https://example.com", false)]),
                block(BlockKind::Code, vec![span("let x = 1;", true)]),
            ],
            ..CleanedDocument::default()
        })
    }
}

/// Ends a sentence at a `.` followed by whitespace or the end of the text.
struct FakeSplitter;

impl SentenceSplitter for FakeSplitter {
    fn split(&self, text: &str) -> Vec<Range<usize>> {
        let mut ranges = Vec::new();
        let mut start = 0;
        let bytes = text.as_bytes();
        for (index, byte) in bytes.iter().enumerate() {
            let at_end = bytes.get(index + 1).is_none_or(u8::is_ascii_whitespace);
            if *byte == b'.' && at_end {
                ranges.push(start..index + 1);
                start = index + 1;
            }
        }
        ranges.push(start..text.len());
        ranges.into_iter().filter_map(|range| trim(text, range)).collect()
    }
}

fn trim(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let piece = &text[range.clone()];
    let start = range.start + (piece.len() - piece.trim_start().len());
    let trimmed = piece.trim();
    (!trimmed.is_empty()).then(|| start..start + trimmed.len())
}

/// Speaks `af_heart` only; counts its calls.
#[derive(Default)]
pub struct FakeEngine {
    calls: AtomicUsize,
}

impl FakeEngine {
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl SpeechEngine for FakeEngine {
    fn id(&self) -> &str {
        "fake-engine"
    }

    fn voices(&self) -> Vec<Voice> {
        vec![Voice { id: VoiceId::new(DEFAULT_VOICE), name: "Heart".into(), language: VoiceLanguage::EnUs, gender: VoiceGender::Female }]
    }

    fn sample_rate(&self) -> u32 {
        FAKE_SAMPLE_RATE
    }

    fn synthesize(&self, request: SpeechRequest) -> AppResult<Audio> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(Audio { samples: vec![0.25; request.text.len() * FAKE_SAMPLES_PER_CHAR], sample_rate: FAKE_SAMPLE_RATE })
    }
}

/// A [`FakeEngine`] that holds its first sentence until it is released, so what is asked for after that waits in the queue.
#[derive(Default)]
pub struct HeldEngine {
    inner: FakeEngine,
    spoken: Mutex<Vec<String>>,
    is_released: Mutex<bool>,
    released: Condvar,
}

impl HeldEngine {
    /// Every sentence it was given, also the one it holds.
    pub fn spoken(&self) -> Vec<String> {
        self.spoken.lock().unwrap().clone()
    }

    pub async fn wait_until_held(&self) {
        while self.spoken().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    pub fn release(&self) {
        *self.is_released.lock().unwrap() = true;
        self.released.notify_all();
    }
}

impl SpeechEngine for HeldEngine {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn voices(&self) -> Vec<Voice> {
        self.inner.voices()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn synthesize(&self, request: SpeechRequest) -> AppResult<Audio> {
        self.spoken.lock().unwrap().push(request.text.clone());
        drop(self.released.wait_while(self.is_released.lock().unwrap(), |is_released| !*is_released).unwrap());
        self.inner.synthesize(request)
    }
}

/// Writes `"FAKE:<samples appended>"` to the real export path. It can be unavailable, or hold every export at its start.
pub struct TestExporter {
    data_dir: PathBuf,
    unavailable: bool,
    held: Mutex<bool>,
    changed: Condvar,
    written: Arc<Mutex<Vec<u8>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExporterMode {
    Ready,
    Unavailable,
    Held,
}

impl TestExporter {
    fn new(data_dir: &Path, unavailable: bool, held: bool) -> Self {
        Self { data_dir: data_dir.to_path_buf(), unavailable, held: Mutex::new(held), changed: Condvar::new(), written: Arc::default() }
    }

    /// The bytes of the last finished export.
    pub fn file_bytes(&self) -> Vec<u8> {
        self.written.lock().unwrap().clone()
    }

    pub fn release(&self) {
        *self.held.lock().unwrap() = false;
        self.changed.notify_all();
    }
}

impl AudioExporter for TestExporter {
    fn check_available(&self) -> AppResult<()> {
        if self.unavailable { Err(AppError::new(ErrorName::ExporterUnavailable)) } else { Ok(()) }
    }

    fn begin_part(&self, target: &ExportTarget, part_index: u32, sample_rate: u32) -> AppResult<Box<dyn ExportWriter>> {
        self.check_available()?;
        let mut held = self.held.lock().unwrap();
        while *held {
            held = self.changed.wait(held).unwrap();
        }
        let path = self.data_dir.join("exports").join("parts").join(target.export_id.as_str()).join(format!("{part_index}.wav"));
        Ok(Box::new(TestPartWriter { index: part_index, path, sample_rate, samples: 0 }))
    }

    fn assemble(&self, target: &ExportTarget, parts: &[ExportPart], _chapters: &[ChapterMark]) -> AppResult<ExportedFile> {
        let path = self.data_dir.join("exports").join(target.document_id.as_str()).join(format!("{}.{}", target.file_stem, target.format.extension()));
        let bytes = format!("FAKE:{}", parts.iter().map(|part| part.samples).sum::<u64>()).into_bytes();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        *self.written.lock().unwrap() = bytes.clone();
        Ok(ExportedFile { path, size_bytes: bytes.len() as u64 })
    }

    fn discard_parts(&self, _export_id: &ExportId) -> AppResult<()> {
        Ok(())
    }

    fn parts_bytes(&self) -> AppResult<u64> {
        Ok(0)
    }

    fn delete_file(&self, path: &Path) -> AppResult<()> {
        std::fs::remove_file(path).map_err(|error| AppError::new(ErrorName::StorageFailed).with_source(error))
    }
}

/// Counts samples; the parts are never read, so nothing is written.
struct TestPartWriter {
    index: u32,
    path: PathBuf,
    sample_rate: u32,
    samples: u64,
}

impl ExportWriter for TestPartWriter {
    fn append(&mut self, audio: &Audio) -> AppResult<()> {
        self.samples += audio.samples.len() as u64;
        Ok(())
    }

    fn finish(self: Box<Self>) -> AppResult<ExportPart> {
        Ok(ExportPart { index: self.index, path: self.path, samples: self.samples, sample_rate: self.sample_rate })
    }
}

pub struct TestApp {
    pub router: Router,
    pub state: AppState,
    pub engine: Arc<FakeEngine>,
    pub exporter: Arc<TestExporter>,
    pub data_dir: TempDir,
}

impl Drop for TestApp {
    /// A held export would block the runner thread from stopping.
    fn drop(&mut self) {
        self.exporter.release();
    }
}

impl TestApp {
    /// Read-ahead is off, so the engine only speaks the requested sentences.
    pub fn new() -> Self {
        Self::with_read_ahead(NO_READ_AHEAD)
    }

    pub fn with_read_ahead(read_ahead: ReadAheadSettings) -> Self {
        let engine = Arc::new(FakeEngine::default());
        Self::build(Some(engine.clone()), engine, read_ahead, ExporterMode::Ready)
    }

    /// With a real engine; `engine` call counts then stay 0.
    pub fn with_engine(engine: Arc<dyn SpeechEngine>) -> Self {
        Self::build(Some(engine), Arc::default(), NO_READ_AHEAD, ExporterMode::Ready)
    }

    /// The app as it runs when the speech engine failed to load.
    pub fn without_engine() -> Self {
        Self::build(None, Arc::default(), NO_READ_AHEAD, ExporterMode::Ready)
    }

    /// As when ffmpeg is missing.
    pub fn without_exporter() -> Self {
        let engine = Arc::new(FakeEngine::default());
        Self::build(Some(engine.clone()), engine, NO_READ_AHEAD, ExporterMode::Unavailable)
    }

    /// Every export waits at its start until the app is dropped.
    pub fn with_blocked_exports() -> Self {
        let engine = Arc::new(FakeEngine::default());
        Self::build(Some(engine.clone()), engine, NO_READ_AHEAD, ExporterMode::Held)
    }

    fn build(engine: Option<Arc<dyn SpeechEngine>>, fake: Arc<FakeEngine>, read_ahead: ReadAheadSettings, mode: ExporterMode) -> Self {
        let data_dir = TempDir::new().unwrap();
        let exporter = Arc::new(TestExporter::new(data_dir.path(), mode == ExporterMode::Unavailable, mode == ExporterMode::Held));
        let state = state_with(data_dir.path(), engine, read_ahead, exporter.clone());
        let router = build_app(state.clone(), HeaderValue::from_static(TEST_ORIGIN));
        Self { router, state, engine: fake, exporter, data_dir }
    }

    pub async fn send(&self, request: Request<Body>) -> (StatusCode, HeaderMap, Bytes) {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        (parts.status, parts.headers, body.collect().await.unwrap().to_bytes())
    }

    pub async fn json(&self, request: Request<Body>) -> (StatusCode, Value) {
        let (status, _, bytes) = self.send(request).await;
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    /// Uploads [`PDF_BYTES`] and returns the new document id.
    pub async fn import_book(&self) -> String {
        let (status, body) = self.json(upload("Book.pdf", PDF_BYTES)).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        body["document"]["id"].as_str().unwrap().to_string()
    }
}

fn state_with(data_dir: &Path, engine: Option<Arc<dyn SpeechEngine>>, read_ahead: ReadAheadSettings, exporter: Arc<TestExporter>) -> AppState {
    let library = Arc::new(FsDocumentRepository::new(data_dir));
    let audio_cache = Arc::new(FsAudioCache::open(data_dir, AUDIO_CACHE_MAX_BYTES).unwrap());
    let adapters = Adapters {
        hasher: Arc::new(Sha256ContentHasher),
        pdf_source: Arc::new(FakePdfSource),
        figure_source: Arc::new(FakePdfSource),
        page_source: Some(Arc::new(FakePdfSource)),
        cleaner: Arc::new(FakeCleaner),
        splitter: Arc::new(FakeSplitter),
        reader: library.clone(),
        writer: library,
        openings: Arc::default(),
        waiting_places: Arc::new(FsWaitingPlaces::new(data_dir)),
        corrections: Arc::new(FsCorrectionStore::new(data_dir)),
        clock: Arc::new(SystemClock),
        speech_engine: engine,
        speech_engine_load_ms: None,
        audio_cache: audio_cache.clone(),
        audio_retention: audio_cache,
        audio_encoder: Arc::new(WavEncoder),
        audio_decoder: Arc::new(WavDecoder),
        voice_samples: Arc::new(FsVoiceSampleCache::new(data_dir)),
        exporter,
        export_records: Arc::new(FsExportRecordStore::new(data_dir)),
        time_stretch: Some(Arc::new(SonicTimeStretch)),
    };
    let export = ExportSettings { short_file_names: true, ..ExportSettings::default() };
    let settings = Settings { import_max_bytes: UPLOAD_MAX_BYTES, default_voice: VoiceId::new(DEFAULT_VOICE), read_ahead, export };
    let services = assemble(adapters, settings).unwrap();
    AppState { services, upload_max_bytes: UPLOAD_MAX_BYTES, running: RunningRequests::default() }
}

pub fn get(path: &str) -> Request<Body> {
    Request::builder().uri(path).body(Body::empty()).unwrap()
}

pub fn put_json(path: &str, body: &str) -> Request<Body> {
    Request::builder().method("PUT").uri(path).header(header::CONTENT_TYPE, "application/json").body(Body::from(body.to_string())).unwrap()
}

/// A multipart upload with one `file` part.
pub fn upload(file_name: &str, bytes: &[u8]) -> Request<Body> {
    multipart(&[("file", Some(file_name), bytes)])
}

pub fn multipart(parts: &[(&str, Option<&str>, &[u8])]) -> Request<Body> {
    let mut body = Vec::new();
    for (name, file_name, bytes) in parts {
        let file_name = file_name.map(|file_name| format!("; filename=\"{file_name}\"")).unwrap_or_default();
        body.extend_from_slice(
            format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"{file_name}\r\nContent-Type: application/pdf\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    Request::builder()
        .method("POST")
        .uri(crate::routes::DOCUMENTS_PATH)
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={BOUNDARY}"))
        .body(Body::from(body))
        .unwrap()
}

pub fn error_name(body: &Value) -> &str {
    body["error"]["name"].as_str().unwrap_or_default()
}
