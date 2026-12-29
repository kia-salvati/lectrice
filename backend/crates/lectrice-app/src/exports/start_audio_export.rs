use std::sync::Arc;

use lectrice_domain::{
    AppError, AppResult, AudioExport, AudioExporter, CorrectionStore, Corrections, DocumentId, DocumentReader, ErrorName, ExportFormat, ExportRange,
    ExportSpeed, PauseStyle, ReadAloud, SpeechEngine, TimeStretch, VoiceId,
};
use tracing::{info, warn};

use super::carry_over::exported_text;
use super::jobs::{ExportJobs, ExportSettings, NewExport};
use super::plan::{PlanOptions, check_range, export_plan};
use crate::{RequestContext, UseCase};

#[derive(Debug, Clone)]
pub struct StartAudioExportArgs {
    pub document_id: DocumentId,
    pub voice_id: VoiceId,
    pub format: ExportFormat,
    /// Read code, tables and captions instead of their cues, like the player's "Read code & tables aloud".
    pub read_aloud: ReadAloud,
    /// For the whole file; an export that continues keeps the one it was started with.
    pub pauses: PauseStyle,
    /// Baked into the file.
    pub speed: ExportSpeed,
    /// The model bundle to make it with; `None` is the loaded one. Another one's job waits until that one is loaded.
    pub engine_id: Option<String>,
    /// Only these sentences; `None` is the whole book.
    pub range: Option<ExportRange>,
    /// The shell's name for the range (only it knows the book's chapter numbering), added to the title tag.
    pub range_label: Option<String>,
}

/// Queues an export (spec §4a), or continues a paused one for the same file. Refused up front when the voice, the
/// document, the range, the speed or the exporter can't be used, or (`StorageFull`) when a new one wouldn't fit on the
/// drive. One that continues isn't measured: it keeps its parts and pauses again if the drive is still full.
pub struct StartAudioExport {
    jobs: Arc<ExportJobs>,
    engine: Arc<dyn SpeechEngine>,
    reader: Arc<dyn DocumentReader>,
    exporter: Arc<dyn AudioExporter>,
    time_stretch: Option<Arc<dyn TimeStretch>>,
    corrections: Arc<dyn CorrectionStore>,
    settings: ExportSettings,
}

pub struct StartAudioExportDeps {
    pub jobs: Arc<ExportJobs>,
    pub engine: Arc<dyn SpeechEngine>,
    pub reader: Arc<dyn DocumentReader>,
    pub exporter: Arc<dyn AudioExporter>,
    pub time_stretch: Option<Arc<dyn TimeStretch>>,
    /// Those in use when an export is started are used for the whole file, however often it is continued.
    pub corrections: Arc<dyn CorrectionStore>,
}

impl StartAudioExport {
    pub fn new(deps: StartAudioExportDeps, settings: ExportSettings) -> Self {
        let StartAudioExportDeps { jobs, engine, reader, exporter, time_stretch, corrections } = deps;
        Self { jobs, engine, reader, exporter, time_stretch, corrections, settings }
    }

    fn check_space(&self, output_ms: u64) -> AppResult<()> {
        let space = match self.exporter.space_for(output_ms, self.engine.sample_rate()) {
            Ok(space) => space,
            Err(error) => {
                warn!(service = Self::NAME, error = %error, "free space unknown; going ahead");
                return Ok(());
            }
        };
        let Some(space) = space else { return Ok(()) };
        info!(service = Self::NAME, output_ms, needed_bytes = space.needed_bytes, free_bytes = space.free_bytes, "export space checked");
        if space.fits() { Ok(()) } else { Err(AppError::no_room(space)) }
    }
}

impl UseCase for StartAudioExport {
    const NAME: &'static str = "StartAudioExport";
    type Args = StartAudioExportArgs;
    type Output = AudioExport;

    fn run(&self, ctx: &RequestContext, args: StartAudioExportArgs) -> AppResult<AudioExport> {
        let StartAudioExportArgs { document_id, voice_id, format, read_aloud, pauses, speed, engine_id, range, range_label } = args;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %document_id, voice_id = %voice_id, format = format.extension(), ?read_aloud, ?pauses, speed_percent = speed.percent(), engine_id = engine_id.as_deref(), ranged = range.is_some(), "starting audio export");

        if !self.engine.voices().iter().any(|voice| voice.id == voice_id) {
            return Err(AppError::new(ErrorName::VoiceUnknown).with_detail(format!("voice {voice_id}")));
        }
        if !speed.is_normal() && self.time_stretch.is_none() {
            return Err(AppError::new(ErrorName::RequestInvalid).with_detail("this build can't bake a speed into exports"));
        }
        let engine_id = engine_id.map(|id| id.trim().to_string()).unwrap_or_else(|| self.engine.id().to_string());
        if engine_id.is_empty() {
            return Err(AppError::new(ErrorName::RequestInvalid).with_detail("engine id must not be empty"));
        }
        let document = self.reader.find(&document_id)?;
        info!(service = Self::NAME, doc_id = %document_id, found = document.is_some(), "document loaded");
        let document = document.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        if let Some(range) = range {
            check_range(&document, range)?;
        }

        self.exporter.check_available()?;
        info!(service = Self::NAME, "exporter available");

        let options = PlanOptions { read_aloud, max_sentences: self.settings.max_sentences, part_minutes: self.settings.part_minutes, range };
        let plan = export_plan(&document, options);
        if range.is_some() && plan.sentences == 0 {
            return Err(AppError::new(ErrorName::RequestInvalid).with_detail("the range has nothing to read"));
        }
        let output_ms = (plan.length().ms(pauses) as f64 / f64::from(speed.as_factor())).round() as u64;
        let (sentences_total, parts_total) = (plan.sentences, u32::try_from(plan.parts.len()).unwrap_or(u32::MAX));
        let range_label = range.and(range_label.map(|label| label.trim().to_string()).filter(|label| !label.is_empty()));
        let new = NewExport {
            text: exported_text(&document, range),
            corrections: Corrections::chosen(&self.corrections.choices()),
            document_id,
            voice_id,
            format,
            engine_id,
            speed,
            range,
            range_label,
            read_aloud,
            pauses,
            sentences_total,
            parts_total,
        };
        if !self.jobs.continues(&new) {
            self.check_space(output_ms)?;
        }
        let (export, created) = self.jobs.enqueue(new)?;
        info!(service = Self::NAME, export_id = %export.id, created, status = ?export.status, sentences_total = export.sentences_total, waiting_for_engine = export.waiting_for_engine, "audio export queued");
        Ok(export)
    }
}
