//! The one place that wires adapters into services. Every shell (the HTTP server, the mobile bindings) picks its
//! adapters and settings, then calls [`assemble`], so the shells can't drift apart.

use std::sync::Arc;
use std::time::Duration;

use lectrice_domain::{
    AppError, AppResult, AudioCache, AudioDecoder, AudioEncoder, AudioExporter, AudioRetention, Clock, ContentHasher, CorrectionStore, DocumentCleaner,
    DocumentReader, DocumentWriter, ErrorName, ExportRecordStore, PdfFigureSource, PdfPageSource, PdfTextSource, SentenceSplitter, SpeechEngine, SpeechHelper,
    TimeStretch, VoiceId, VoiceSampleCache, WaitingPlaces,
};
use tracing::{info, warn};

use crate::backup::{CountWaitingPlaces, ForgetWaitingPlaces, InspectBackup, MakeBackup, RestoreBackup, RestoreBackupDeps};
use crate::corrections::{ListCorrections, SwitchCorrection};
use crate::documents::{
    DeleteBookmark, DocumentDeps, DocumentPipeline, FindDocuments, GetDocument, GetDocumentSummary, GetFigureImage, GetPageImage, ImportPdf, ListBookmarks,
    ListDamagedBooks, ListRecentDocuments, Openings, RestoredPlaces, SaveReadingPosition, SearchDocument, SearchMemory, SetBookmark,
};
use crate::exports::{
    CancelAudioExport, DeleteAudioExport, EstimateAudioExport, ExportDeps, ExportJobs, ExportSettings, ExportSpeech, GetAudioExport, GetAudioExportFile,
    ListAllAudioExports, ListAudioExports, MarkExportSaved, PauseAudioExport, PauseAudioExports, ResumeAudioExport, ResumeAudioExports, StartAudioExport,
    StartAudioExportDeps,
};
use crate::library::{
    ClearAudioCache, ClearDocumentAudio, DeleteUnfinishedImports, GetStorageUsage, PurgeRemovedDocuments, PurgeRemovedDocumentsArgs, RemoveDocument,
    RenameDocument, RestoreDocument,
};
use crate::speech::{
    GetSpeechStats, HelperFill, HelperFillDeps, HelperWait, ListVoices, PrepareDeps, PrepareJobs, ReadAhead, ReadAheadDeps, ReadAheadSettings,
    SetReadAheadMinutes, SpeakSentence, SpeakSentenceDeps, SpeakVoiceSample, SpeechWorker, StopAllReadAhead, StopReadAhead, SynthesisGate,
};
use crate::{RequestContext, STARTUP_REQUEST_ID, UseCase};

const NAME: &str = "assemble";

/// Every adapter the services need, so tests can assemble the app with fakes.
pub struct Adapters {
    pub hasher: Arc<dyn ContentHasher>,
    pub pdf_source: Arc<dyn PdfTextSource>,
    /// Usually the same object as `pdf_source`.
    pub figure_source: Arc<dyn PdfFigureSource>,
    /// The PDF worker's reader, the same object as `pdf_source`: PDFs take turns in it. `None` when PDFs are read in this process,
    /// where no page may be drawn; asking for one is then `PdfReaderMissing`.
    pub page_source: Option<Arc<dyn PdfPageSource>>,
    pub cleaner: Arc<dyn DocumentCleaner>,
    pub splitter: Arc<dyn SentenceSplitter>,
    pub reader: Arc<dyn DocumentReader>,
    pub writer: Arc<dyn DocumentWriter>,
    /// Made once and kept when the services are assembled again: work the old ones still do goes on meanwhile.
    pub openings: Arc<Openings>,
    /// Restored places of books whose PDF isn't here yet.
    pub waiting_places: Arc<dyn WaitingPlaces>,
    /// The choices in the list of corrections. Made once and kept when the services are assembled again: it reads its file only once.
    pub corrections: Arc<dyn CorrectionStore>,
    pub clock: Arc<dyn Clock>,
    /// `None` when the engine failed to load (or isn't installed yet).
    pub speech_engine: Option<Arc<dyn SpeechEngine>>,
    /// How long the shell took to load the engine, for the speech stats.
    pub speech_engine_load_ms: Option<u32>,
    pub audio_cache: Arc<dyn AudioCache>,
    /// Usually the same object as `audio_cache`.
    pub audio_retention: Arc<dyn AudioRetention>,
    pub audio_encoder: Arc<dyn AudioEncoder>,
    /// Reads cached clips back, for exports and to add the listener's pauses.
    pub audio_decoder: Arc<dyn AudioDecoder>,
    pub voice_samples: Arc<dyn VoiceSampleCache>,
    pub exporter: Arc<dyn AudioExporter>,
    pub export_records: Arc<dyn ExportRecordStore>,
    /// Bakes a speed into exports; without it only 1x exports are accepted.
    pub time_stretch: Option<Arc<dyn TimeStretch>>,
}

pub struct Settings {
    /// The largest PDF that is read.
    pub import_max_bytes: usize,
    pub default_voice: VoiceId,
    pub read_ahead: ReadAheadSettings,
    pub export: ExportSettings,
}

/// What only some shells give the speech services: the desktop shares the CPU with the phones it helps, and
/// the phone may have a helper computer.
#[derive(Default)]
pub struct SpeechOptions {
    /// Every synthesis waits for its turn here, ranked by its job's priority.
    pub gate: Option<Arc<dyn SynthesisGate>>,
    /// The phone's helper computer; `SpeechServices::helper` drives it.
    pub helper: Option<Arc<dyn SpeechHelper>>,
    pub helper_wait: HelperWait,
}

/// Every use case, built once. Speech and exports are `None` without a speech engine; the library always works.
#[derive(Clone)]
pub struct Services {
    pub documents: Arc<DocumentServices>,
    pub library: Arc<LibraryServices>,
    pub corrections: Arc<CorrectionServices>,
    pub speech: Option<Arc<SpeechServices>>,
    /// `None` without the speech engine: exports need it.
    pub exports: Option<Arc<ExportServices>>,
}

impl Services {
    pub fn speech(&self) -> AppResult<Arc<SpeechServices>> {
        self.speech.clone().ok_or_else(engine_unavailable)
    }

    pub fn exports(&self) -> AppResult<Arc<ExportServices>> {
        self.exports.clone().ok_or_else(engine_unavailable)
    }
}

fn engine_unavailable() -> AppError {
    AppError::new(ErrorName::SpeechEngineUnavailable).with_detail("the speech engine failed to start")
}

pub struct DocumentServices {
    pub import_pdf: ImportPdf,
    pub get_document: GetDocument,
    pub summary: GetDocumentSummary,
    pub figure_image: GetFigureImage,
    pub page_image: GetPageImage,
    pub list_recent: ListRecentDocuments,
    pub find: FindDocuments,
    pub list_damaged: ListDamagedBooks,
    pub save_position: SaveReadingPosition,
    pub list_bookmarks: ListBookmarks,
    pub set_bookmark: SetBookmark,
    pub delete_bookmark: DeleteBookmark,
    pub search: SearchDocument,
    search_memory: Arc<SearchMemory>,
    openings: Arc<Openings>,
    cleaner_version: u32,
}

impl DocumentServices {
    /// A document summary with an older `cleaner_version` is cleaned again when it is opened.
    pub fn current_cleaner_version(&self) -> u32 {
        self.cleaner_version
    }

    /// The system asks for memory: drops what can be made again.
    pub fn release_memory(&self) {
        self.search_memory.clear();
    }

    /// The app is closing: cancels the imports and updates that run, and waits a moment until they have cleaned up.
    pub fn stop_openings(&self) {
        self.openings.stop();
    }
}

/// Renaming and removing books, backups, and the storage screens: none of it needs the speech engine.
pub struct LibraryServices {
    pub rename: RenameDocument,
    pub remove: RemoveDocument,
    pub restore: RestoreDocument,
    pub purge_removed: PurgeRemovedDocuments,
    pub delete_unfinished: DeleteUnfinishedImports,
    pub clear_document_audio: ClearDocumentAudio,
    pub storage_usage: GetStorageUsage,
    pub clear_audio_cache: ClearAudioCache,
    pub list_all_exports: ListAllAudioExports,
    pub delete_export: DeleteAudioExport,
    pub mark_export_saved: MarkExportSaved,
    pub make_backup: MakeBackup,
    pub inspect_backup: InspectBackup,
    pub restore_backup: RestoreBackup,
    /// Restored places of books that aren't here.
    pub count_waiting: CountWaitingPlaces,
    pub forget_waiting: ForgetWaitingPlaces,
}

/// "Words from Lectrice", the list of corrections of what is spoken. It needs no speech engine.
pub struct CorrectionServices {
    pub list: ListCorrections,
    pub switch: SwitchCorrection,
}

pub struct SpeechServices {
    pub list_voices: ListVoices,
    pub speak_sentence: SpeakSentence,
    pub voice_sample: SpeakVoiceSample,
    pub stats: GetSpeechStats,
    pub stop_read_ahead: StopReadAhead,
    pub stop_all_read_ahead: StopAllReadAhead,
    pub set_read_ahead_minutes: SetReadAheadMinutes,
    /// Making a range of a book ahead of time, for phones slower than real time (C21).
    pub prepare: Arc<PrepareJobs>,
    /// The helper computer's fill, when the shell gave a helper; the shell starts and stops it.
    pub helper: Option<Arc<HelperFill>>,
}

pub struct ExportServices {
    pub start: StartAudioExport,
    pub estimate: EstimateAudioExport,
    pub get: GetAudioExport,
    pub list: ListAudioExports,
    pub pause: PauseAudioExport,
    pub pause_all: PauseAudioExports,
    /// Continues what the system or an engine switch paused.
    pub resume: ResumeAudioExports,
    /// Continues one export, whatever paused it.
    pub resume_one: ResumeAudioExport,
    pub cancel: CancelAudioExport,
    pub file: GetAudioExportFile,
}

/// Paused exports stay paused: the shell decides when they continue (`ExportServices::resume`). Removed books are not
/// purged here, because a shell assembles again on every engine reload: see [`purge_removed_at_start`].
pub fn assemble(adapters: Adapters, settings: Settings) -> AppResult<Services> {
    assemble_with(adapters, settings, SpeechOptions::default())
}

/// [`assemble`] with the options only some shells have.
pub fn assemble_with(adapters: Adapters, settings: Settings, options: SpeechOptions) -> AppResult<Services> {
    let Adapters {
        hasher,
        pdf_source,
        figure_source,
        page_source,
        cleaner,
        splitter,
        reader,
        writer,
        openings,
        waiting_places,
        corrections,
        clock,
        speech_engine,
        speech_engine_load_ms,
        audio_cache,
        audio_retention,
        audio_encoder,
        audio_decoder,
        voice_samples,
        exporter,
        export_records,
        time_stretch,
    } = adapters;
    let cleaner_version = cleaner.version();
    let pipeline = Arc::new(DocumentPipeline::new(pdf_source, figure_source, cleaner, splitter));
    let speech = match &speech_engine {
        Some(engine) => {
            check_default_voice(engine.as_ref(), &settings.default_voice)?;
            let worker = Arc::new(SpeechWorker::start_gated(engine.clone(), options.gate.clone())?);
            let deps = ReadAheadDeps {
                worker: worker.clone(),
                reader: reader.clone(),
                cache: audio_cache.clone(),
                retention: audio_retention.clone(),
                encoder: audio_encoder.clone(),
            };
            Some((engine.clone(), worker, Arc::new(ReadAhead::new(deps, settings.read_ahead)?)))
        }
        None => None,
    };

    let export_deps = ExportDeps {
        speech: speech.as_ref().map(|(engine, worker, _)| ExportSpeech { worker: worker.clone(), engine: engine.clone() }),
        reader: reader.clone(),
        cache: audio_cache.clone(),
        decoder: audio_decoder.clone(),
        exporter: exporter.clone(),
        store: export_records,
        clock: clock.clone(),
        time_stretch: time_stretch.clone(),
    };
    let jobs = Arc::new(ExportJobs::start(export_deps, settings.export)?);
    let restored = Arc::new(RestoredPlaces::new(reader.clone(), writer.clone(), waiting_places.clone(), &jobs));
    let deps = DocumentDeps {
        pipeline: pipeline.clone(),
        reader: reader.clone(),
        writer: writer.clone(),
        retention: audio_retention.clone(),
        clock: clock.clone(),
        openings: openings.clone(),
    };
    let search_memory = Arc::new(SearchMemory::default());
    let documents = Arc::new(DocumentServices {
        import_pdf: ImportPdf::new(hasher, deps.clone(), restored.clone(), settings.import_max_bytes),
        summary: GetDocumentSummary::new(pipeline, reader.clone(), writer.clone()),
        get_document: GetDocument::new(deps),
        figure_image: GetFigureImage::new(reader.clone()),
        page_image: GetPageImage::new(reader.clone(), page_source),
        list_recent: ListRecentDocuments::new(reader.clone()),
        find: FindDocuments::new(reader.clone()),
        list_damaged: ListDamagedBooks::new(reader.clone()),
        save_position: SaveReadingPosition::new(reader.clone(), writer.clone(), clock.clone()),
        list_bookmarks: ListBookmarks::new(reader.clone()),
        set_bookmark: SetBookmark::new(reader.clone(), writer.clone(), clock.clone()),
        delete_bookmark: DeleteBookmark::new(reader.clone(), writer.clone()),
        search: SearchDocument::new(reader.clone(), search_memory.clone()),
        search_memory: search_memory.clone(),
        openings: openings.clone(),
        cleaner_version,
    });
    let restore_deps = RestoreBackupDeps {
        reader: reader.clone(),
        writer: writer.clone(),
        waiting: waiting_places.clone(),
        corrections: corrections.clone(),
        openings: openings.clone(),
        jobs: jobs.clone(),
        clock: clock.clone(),
    };
    let read_ahead = speech.as_ref().map(|(_, _, read_ahead)| read_ahead.clone());
    let library = Arc::new(LibraryServices {
        make_backup: MakeBackup::new(reader.clone(), waiting_places.clone(), corrections.clone(), openings.clone(), clock.clone()),
        inspect_backup: InspectBackup::new(reader.clone(), clock.clone()),
        restore_backup: RestoreBackup::new(restore_deps),
        count_waiting: CountWaitingPlaces::new(waiting_places.clone()),
        forget_waiting: ForgetWaitingPlaces::new(waiting_places),
        rename: RenameDocument::new(reader.clone(), writer.clone(), jobs.clone()),
        remove: RemoveDocument::new(reader.clone(), writer.clone(), clock, read_ahead, search_memory, openings.clone()),
        restore: RestoreDocument::new(reader.clone(), writer.clone(), openings.clone(), restored.clone()),
        purge_removed: PurgeRemovedDocuments::new(reader.clone(), writer.clone(), audio_retention.clone(), jobs.clone(), openings),
        delete_unfinished: DeleteUnfinishedImports::new(writer, restored),
        clear_document_audio: ClearDocumentAudio::new(audio_retention.clone()),
        storage_usage: GetStorageUsage::new(reader.clone(), audio_retention.clone(), jobs.clone(), exporter.clone()),
        clear_audio_cache: ClearAudioCache::new(audio_retention.clone()),
        list_all_exports: ListAllAudioExports::new(jobs.clone()),
        delete_export: DeleteAudioExport::new(jobs.clone()),
        mark_export_saved: MarkExportSaved::new(jobs.clone()),
    });
    let words = Arc::new(CorrectionServices { list: ListCorrections::new(corrections.clone()), switch: SwitchCorrection::new(corrections.clone()) });
    let Some((engine, worker, read_ahead)) = speech else {
        return Ok(Services { documents, library, corrections: words, speech: None, exports: None });
    };
    let helper = options.helper.map(|helper| {
        HelperFill::new(HelperFillDeps {
            helper,
            engine: engine.clone(),
            reader: reader.clone(),
            cache: audio_cache.clone(),
            retention: audio_retention.clone(),
            encoder: audio_encoder.clone(),
            read_ahead: read_ahead.clone(),
        })
    });
    let prepare = Arc::new(PrepareJobs::new(PrepareDeps {
        engine: engine.clone(),
        worker: worker.clone(),
        reader: reader.clone(),
        cache: audio_cache.clone(),
        retention: audio_retention.clone(),
        encoder: audio_encoder.clone(),
        corrections: corrections.clone(),
        helper: helper.clone(),
    }));
    let speech = SpeechServices {
        list_voices: ListVoices::new(engine.clone(), settings.default_voice),
        speak_sentence: SpeakSentence::new(SpeakSentenceDeps {
            engine: engine.clone(),
            worker: worker.clone(),
            reader: reader.clone(),
            cache: audio_cache,
            encoder: audio_encoder.clone(),
            decoder: audio_decoder.clone(),
            corrections: corrections.clone(),
            read_ahead: read_ahead.clone(),
            helper: helper.clone(),
            helper_wait: options.helper_wait,
        }),
        voice_sample: SpeakVoiceSample::new(engine.clone(), worker.clone(), voice_samples, audio_encoder, audio_decoder),
        stats: GetSpeechStats::new(engine.clone(), worker, speech_engine_load_ms),
        stop_read_ahead: StopReadAhead::new(read_ahead.clone()),
        stop_all_read_ahead: StopAllReadAhead::new(read_ahead.clone()),
        set_read_ahead_minutes: SetReadAheadMinutes::new(read_ahead),
        prepare,
        helper,
    };
    let start_deps =
        StartAudioExportDeps { jobs: jobs.clone(), engine: engine.clone(), reader: reader.clone(), exporter, time_stretch, corrections: corrections.clone() };
    let exports = ExportServices {
        start: StartAudioExport::new(start_deps, settings.export),
        estimate: EstimateAudioExport::new(engine.clone(), reader.clone(), audio_retention, corrections, settings.export),
        get: GetAudioExport::new(jobs.clone()),
        list: ListAudioExports::new(jobs.clone(), reader.clone()),
        pause: PauseAudioExport::new(jobs.clone()),
        pause_all: PauseAudioExports::new(jobs.clone()),
        resume: ResumeAudioExports::new(jobs.clone()),
        resume_one: ResumeAudioExport::new(jobs.clone()),
        cancel: CancelAudioExport::new(jobs.clone()),
        file: GetAudioExportFile::new(jobs, reader, engine),
    };
    Ok(Services { documents, library, corrections: words, speech: Some(Arc::new(speech)), exports: Some(Arc::new(exports)) })
}

/// Deletes the books that were removed and not purged (the app stopped during an undo window), keeping their exports.
/// Every shell calls it once when the app starts, after the first [`assemble`]; never on an engine reload, which would
/// end the undo window of a book removed just before.
pub fn purge_removed_at_start(services: &Services) -> AppResult<()> {
    let purged = services.library.purge_removed.run(&RequestContext::new(STARTUP_REQUEST_ID), PurgeRemovedDocumentsArgs::default())?;
    info!(service = NAME, purged = purged.documents, failed = purged.failed, "removed documents purged at start");
    Ok(())
}

/// Deletes what the last run left of imports that were under way when it ended. Every shell calls it once when the app
/// starts, before the first import. `unchanged_for`: how old it has to be; not zero where another app on the same library
/// may be importing.
pub fn delete_unfinished_at_start(services: &Services, unchanged_for: Duration) {
    if let Err(error) = services.library.delete_unfinished.run(&RequestContext::new(STARTUP_REQUEST_ID), unchanged_for) {
        warn!(service = NAME, error = %error, "unfinished imports of the last run are left behind");
    }
}

fn check_default_voice(engine: &dyn SpeechEngine, default_voice: &VoiceId) -> AppResult<()> {
    if engine.voices().iter().any(|voice| voice.id == *default_voice) {
        return Ok(());
    }
    let detail = format!("default voice {default_voice} is not a voice of engine {}", engine.id());
    Err(AppError::new(ErrorName::VoiceUnknown).with_detail(detail))
}
