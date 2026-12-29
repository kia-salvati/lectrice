//! The server's composition root: picks the concrete adapters from the config, then wires them with
//! `lectrice_app::services::assemble` (shared with the mobile bindings).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lectrice_app::exports::ExportSettings;
use lectrice_app::services::{Adapters, Services, Settings, assemble, delete_unfinished_at_start, purge_removed_at_start};
use lectrice_app::speech::ReadAheadSettings;
use lectrice_app::{RequestContext, STARTUP_REQUEST_ID, UseCase};
use lectrice_domain::cleaning::RuleBasedCleaner;
use lectrice_domain::{AppError, AppResult, AudioExporter, ErrorName, MemoryProbe, PdfPageSource, SpeechEngine, VoiceId};
use lectrice_infra::pdf::worker::{PROGRAM_NAME, WorkerBudget, WorkerProgram};
use lectrice_infra::{
    CachedLibrary, FfmpegExporter, FsAudioCache, FsCorrectionStore, FsDocumentRepository, FsExportRecordStore, FsVoiceSampleCache, FsWaitingPlaces,
    IsolatedPdfReader, KokoroSettings, KokoroVariant, PdfLimits, PdfReader, PdfiumTextSource, SentencexSplitter, Sha256ContentHasher, SonicTimeStretch,
    SystemClock, WavDecoder, WavEncoder,
};
use tracing::{info, warn};

use crate::config::{Config, ExportConfig, PdfConfig, PdfReaderKind, SpeechConfig, SpeechEngineKind};
use crate::running::RunningRequests;
use crate::state::AppState;

const SERVICE: &str = "composition";
const BYTES_PER_MB: u64 = 1024 * 1024;
/// Parsed documents kept in memory (a book's `document.json` is a few hundred KB to a few MB).
const DOCUMENT_CACHE_CAPACITY: usize = 4;
/// Another server may use the same library, and none of its imports leaves its folder alone for this long.
const UNFINISHED_IMPORT_AGE: Duration = Duration::from_secs(15 * 60);

/// Builds the real app from the config and continues exports a stop interrupted. A speech engine that fails to load
/// is logged and reported by `/api/health`; anything else that fails stops the start.
pub fn build_state(config: &Config) -> AppResult<AppState> {
    private_dir(&config.storage.data_dir)?;
    private_dir(config.storage.cache_dir())?;
    let library = Arc::new(CachedLibrary::new(Arc::new(FsDocumentRepository::new(&config.storage.data_dir)), DOCUMENT_CACHE_CAPACITY));
    let audio_cache = Arc::new(open_audio_cache(config)?);
    let (speech_engine, speech_engine_load_ms) = load_speech_engine(&config.speech);
    let pdf = open_pdf_reader(&config.pdf)?;
    let adapters = Adapters {
        hasher: Arc::new(Sha256ContentHasher),
        figure_source: pdf.reader.clone(),
        pdf_source: pdf.reader,
        page_source: pdf.pages,
        cleaner: Arc::new(RuleBasedCleaner),
        splitter: Arc::new(SentencexSplitter),
        reader: library.clone(),
        writer: library,
        openings: Arc::default(),
        waiting_places: Arc::new(FsWaitingPlaces::new(&config.storage.data_dir)),
        corrections: Arc::new(FsCorrectionStore::new(&config.storage.data_dir)),
        clock: Arc::new(SystemClock),
        speech_engine,
        speech_engine_load_ms,
        audio_cache: audio_cache.clone(),
        audio_retention: audio_cache,
        audio_encoder: Arc::new(WavEncoder),
        audio_decoder: Arc::new(WavDecoder),
        voice_samples: Arc::new(FsVoiceSampleCache::new(config.storage.cache_dir())),
        exporter: Arc::new(open_exporter(&config.export, &config.storage.data_dir)?),
        export_records: Arc::new(FsExportRecordStore::new(&config.storage.data_dir)),
        time_stretch: Some(Arc::new(SonicTimeStretch)),
    };
    let read_ahead =
        ReadAheadSettings { read_ahead_minutes: config.audio.read_ahead_minutes, keep_minutes_per_document: config.audio.keep_minutes_per_document };
    // One engine on the desktop, so 1x exports keep their 1.0 file names.
    let export = ExportSettings {
        max_sentences: (config.export.max_sentences > 0).then_some(config.export.max_sentences),
        short_file_names: true,
        ..ExportSettings::default()
    };
    let upload_max_bytes = megabytes_to_bytes(config.upload.max_mb);
    let settings = Settings { import_max_bytes: upload_max_bytes, default_voice: VoiceId::new(config.speech.default_voice.trim()), read_ahead, export };
    let services = assemble(adapters, settings)?;
    purge_removed_at_start(&services)?;
    delete_unfinished_at_start(&services, UNFINISHED_IMPORT_AGE);
    resume_exports(&services)?;
    Ok(AppState { services, upload_max_bytes, running: RunningRequests::default() })
}

/// What reads the PDFs, and what draws their pages.
pub struct PdfAccess {
    pub reader: Arc<dyn PdfReader>,
    /// `None` when PDFs are read in this process: a page is only drawn in the worker.
    pub pages: Option<Arc<dyn PdfPageSource>>,
}

/// The PDF reader the config picks. A missing worker program is logged here and named on the first import
/// (`PdfReaderMissing`); the server still starts.
pub fn open_pdf_reader(config: &PdfConfig) -> AppResult<PdfAccess> {
    match config.reader {
        PdfReaderKind::InProcess => {
            info!(service = SERVICE, "PDFs are read in this process");
            Ok(PdfAccess { reader: Arc::new(PdfiumTextSource::new(&config.pdfium_library)?), pages: None })
        }
        PdfReaderKind::Worker => {
            let program = match &config.worker {
                Some(program) => program.clone(),
                None => WorkerProgram::beside_current_exe(PROGRAM_NAME)?,
            };
            if program.is_file() {
                info!(service = SERVICE, worker = %program.display(), "PDFs are read in a worker program");
            } else {
                warn!(service = SERVICE, worker = %program.display(), "the PDF worker program is missing; imports will fail");
            }
            let launcher = WorkerProgram::new(&program, &config.pdfium_library, WorkerBudget::DESKTOP, memory_probe());
            let reader = Arc::new(IsolatedPdfReader::new(Arc::new(launcher), PdfLimits::DEFAULT));
            Ok(PdfAccess { reader: reader.clone(), pages: Some(reader) })
        }
    }
}

#[cfg(target_os = "linux")]
fn memory_probe() -> Arc<dyn MemoryProbe> {
    Arc::new(lectrice_infra::LinuxMemory)
}

/// The free memory of other systems isn't known to the server: every PDF worker gets its whole budget.
#[cfg(not(target_os = "linux"))]
fn memory_probe() -> Arc<dyn MemoryProbe> {
    struct Unknown;
    impl MemoryProbe for Unknown {
        fn free_memory(&self) -> Option<lectrice_domain::FreeMemory> {
            None
        }
    }
    Arc::new(Unknown)
}

/// Creates the folder and makes it the user's only (0700 on Unix, also when an older version made it): the books,
/// their cleaned text and the audio are nobody else's to read, even where home folders are open to other users.
fn private_dir(dir: &Path) -> AppResult<()> {
    create_private(dir).map_err(|error| AppError::new(ErrorName::StorageFailed).with_detail(format!("cannot prepare {}", dir.display())).with_source(error))
}

#[cfg(unix)]
fn create_private(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    const USER_ONLY: u32 = 0o700;
    std::fs::DirBuilder::new().recursive(true).mode(USER_ONLY).create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(USER_ONLY))
}

#[cfg(not(unix))]
fn create_private(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// The speech engine factory: `speech.engine` picks the adapter.
pub fn build_speech_engine(config: &SpeechConfig) -> AppResult<Arc<dyn SpeechEngine>> {
    match config.engine {
        SpeechEngineKind::Kokoro => load_kokoro(&KokoroSettings {
            model_dir: config.model_dir.clone(),
            variant: KokoroVariant::Fp32,
            num_threads: config.num_threads,
            provider: config.provider.clone(),
        }),
    }
}

#[cfg(feature = "kokoro")]
fn load_kokoro(settings: &KokoroSettings) -> AppResult<Arc<dyn SpeechEngine>> {
    Ok(Arc::new(lectrice_infra::KokoroSpeechEngine::load(settings)?))
}

#[cfg(not(feature = "kokoro"))]
fn load_kokoro(_settings: &KokoroSettings) -> AppResult<Arc<dyn SpeechEngine>> {
    Err(AppError::new(ErrorName::SpeechEngineUnavailable).with_detail("this build has no speech library"))
}

/// The engine and how long it took to load.
fn load_speech_engine(config: &SpeechConfig) -> (Option<Arc<dyn SpeechEngine>>, Option<u32>) {
    let started = Instant::now();
    match build_speech_engine(config) {
        Ok(engine) => {
            let load_seconds = started.elapsed().as_secs_f64();
            info!(
                service = SERVICE,
                engine_id = engine.id(),
                voices = engine.voices().len(),
                num_threads = config.num_threads,
                provider = config.provider.as_str(),
                load_seconds,
                "Speech engine loaded"
            );
            (Some(engine), u32::try_from(started.elapsed().as_millis()).ok())
        }
        Err(error) => {
            warn!(service = SERVICE, engine = ?config.engine, error = %error, "Speech engine failed to load; speech is unavailable");
            (None, None)
        }
    }
}

/// On the desktop an export a stop interrupted continues as soon as the server is up again.
fn resume_exports(services: &Services) -> AppResult<()> {
    let Some(exports) = &services.exports else { return Ok(()) };
    let active = exports.resume.run(&RequestContext::new(STARTUP_REQUEST_ID), ())?;
    info!(service = SERVICE, active = active.len(), "Interrupted exports resumed");
    Ok(())
}

/// Also removes partial files of exports a crash left behind. A missing ffmpeg only disables exports.
fn open_exporter(config: &ExportConfig, data_dir: &std::path::Path) -> AppResult<FfmpegExporter> {
    let exporter = FfmpegExporter::new(config.ffmpeg.trim(), data_dir);
    let removed = exporter.remove_partial_files()?;
    match exporter.check_available() {
        Ok(()) => info!(
            service = SERVICE,
            ffmpeg = config.ffmpeg.trim(),
            max_sentences = config.max_sentences,
            removed_partial_files = removed,
            "Audio exporter ready"
        ),
        Err(error) => {
            warn!(service = SERVICE, ffmpeg = config.ffmpeg.trim(), error = %error, "Audio exporter unavailable; exports will fail with ExporterUnavailable")
        }
    }
    Ok(exporter)
}

fn open_audio_cache(config: &Config) -> AppResult<FsAudioCache> {
    let started = Instant::now();
    let cache = FsAudioCache::open(config.storage.cache_dir(), config.audio.cache_max_mb.saturating_mul(BYTES_PER_MB))?;
    info!(service = SERVICE, cache_max_mb = config.audio.cache_max_mb, scan_ms = started.elapsed().as_millis() as u64, "Audio cache opened");
    Ok(cache)
}

fn megabytes_to_bytes(megabytes: u64) -> usize {
    usize::try_from(megabytes.saturating_mul(BYTES_PER_MB)).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_limit_is_converted_to_bytes() {
        assert_eq!(megabytes_to_bytes(200), 200 * 1024 * 1024);
        assert_eq!(megabytes_to_bytes(u64::MAX), usize::MAX);
    }

    #[cfg(unix)]
    #[test]
    fn the_data_folder_is_the_users_only_also_when_it_existed_before() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let fresh = root.path().join("new").join("data");
        let existing = root.path().join("old");
        std::fs::create_dir(&existing).unwrap();
        std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o755)).unwrap();

        for dir in [&fresh, &existing] {
            private_dir(dir).unwrap();
            assert_eq!(std::fs::metadata(dir).unwrap().permissions().mode() & 0o777, 0o700, "{}", dir.display());
        }
    }
}
