//! The export job registry: every job's state in memory and on disk, and (with a speech engine) one runner thread
//! that exports queued jobs one at a time (the speech worker makes one sentence at a time anyway).
//!
//! States: `queued → running → done | failed | cancelled`, `queued | running → paused → queued` (pause, resume) and
//! `queued | paused → cancelled`. A paused job keeps its finished parts; resuming continues at the first unfinished
//! one. Jobs found queued or running when the registry starts were interrupted by a stop, so they become paused
//! (`System`). Running out of space at any step pauses (`StorageFull`) instead of failing, so no part is lost. So does a
//! voice that is gone (`EngineSwitch`: the shell calls [`ExportJobs::resume_all`] when one works again, as after a change of
//! the model) and one that couldn't read several sentences in a row (`User`). A single sentence that it can't read is left
//! out and counted.
//! Only jobs for the loaded engine run; the others wait in the queue.

use std::collections::hash_map::RandomState;
use std::collections::{HashMap, VecDeque};
use std::hash::BuildHasher;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use lectrice_domain::{
    AppError, AppResult, AudioCache, AudioDecoder, AudioExport, AudioExporter, Clock, Corrections, DocumentId, DocumentReader, ErrorName, ExportFormat,
    ExportId, ExportLocation, ExportRange, ExportRecord, ExportRecordStore, ExportSpeed, ExportStage, ExportStatus, ExportedText, PauseReason, PauseStyle,
    ReadAloud, SpeechEngine, TimeStretch, VoiceId,
};
use tracing::{error, info, warn};

use super::run::{ExportRunner, ExportRunnerDeps, FinishedFile, FinishedPart, Progress, RunOutcome, RunReport};
use crate::speech::SpeechWorker;
use crate::sync::lock;

const NAME: &str = "ExportJobs";
const THREAD_NAME: &str = "export-runner";
/// Listening minutes per export part (Android spec §8.3): at most this much work is lost when an export stops.
const PART_MINUTES: u32 = 10;

/// What exports are made with. Without it, jobs are still kept, listed and deleted, and queued ones wait.
pub struct ExportSpeech {
    pub worker: Arc<SpeechWorker>,
    pub engine: Arc<dyn SpeechEngine>,
}

pub struct ExportDeps {
    pub speech: Option<ExportSpeech>,
    pub reader: Arc<dyn DocumentReader>,
    pub cache: Arc<dyn AudioCache>,
    pub decoder: Arc<dyn AudioDecoder>,
    pub exporter: Arc<dyn AudioExporter>,
    pub store: Arc<dyn ExportRecordStore>,
    pub clock: Arc<dyn Clock>,
    pub time_stretch: Option<Arc<dyn TimeStretch>>,
}

#[derive(Debug, Clone, Copy)]
pub struct ExportSettings {
    /// Exports only the first sentences when set (a short export for testing).
    pub max_sentences: Option<u32>,
    /// Listening minutes per part; 0 puts every sentence in its own part.
    pub part_minutes: u32,
    /// For a shell with a single engine: whole-book 1x exports keep 1.0's `<voiceId>.<ext>` file name.
    pub short_file_names: bool,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self { max_sentences: None, part_minutes: PART_MINUTES, short_file_names: false }
    }
}

/// A job to create. The totals come from the export plan.
#[derive(Debug, Clone)]
pub struct NewExport {
    pub document_id: DocumentId,
    pub voice_id: VoiceId,
    pub format: ExportFormat,
    pub engine_id: String,
    pub speed: ExportSpeed,
    pub range: Option<ExportRange>,
    pub range_label: Option<String>,
    pub read_aloud: ReadAloud,
    pub pauses: PauseStyle,
    pub corrections: Corrections,
    pub sentences_total: u32,
    pub parts_total: u32,
    pub text: ExportedText,
}

/// What makes two exports write the same file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TargetKey<'a> {
    document_id: &'a DocumentId,
    voice_id: &'a VoiceId,
    format: ExportFormat,
    engine_id: &'a str,
    speed: ExportSpeed,
    range: Option<ExportRange>,
}

impl<'a> TargetKey<'a> {
    fn of(export: &'a AudioExport) -> Self {
        Self {
            document_id: &export.document_id,
            voice_id: &export.voice_id,
            format: export.format,
            engine_id: &export.engine_id,
            speed: export.speed,
            range: export.range,
        }
    }

    fn of_new(new: &'a NewExport) -> Self {
        Self { document_id: &new.document_id, voice_id: &new.voice_id, format: new.format, engine_id: &new.engine_id, speed: new.speed, range: new.range }
    }
}

/// What purging a document did to its exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PurgedExports {
    pub cancelled: usize,
    pub deleted: usize,
    pub kept: usize,
}

pub struct ExportJobs {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    registry: Mutex<Registry>,
    wake: Condvar,
    store: Arc<dyn ExportRecordStore>,
    exporter: Arc<dyn AudioExporter>,
    reader: Arc<dyn DocumentReader>,
    clock: Arc<dyn Clock>,
    /// The loaded engine's id; `None` without one.
    engine_id: Option<String>,
}

#[derive(Default)]
struct Registry {
    jobs: HashMap<ExportId, Job>,
    queue: VecDeque<ExportId>,
    shutdown: bool,
    next_number: u64,
}

struct Job {
    record: ExportRecord,
    /// Tells a running export to stop at its next sentence. Replaced when the job is queued again.
    stop: Arc<AtomicBool>,
    /// A record save ran out of space; the stopped run becomes a `StorageFull` pause.
    out_of_space: bool,
    /// Purged while running: dropped (with its parts) once the run stops.
    forget_when_stopped: bool,
}

impl Job {
    fn new(record: ExportRecord) -> Self {
        Self { record, stop: Arc::default(), out_of_space: false, forget_when_stopped: false }
    }
}

struct Claimed {
    record: ExportRecord,
    stop: Arc<AtomicBool>,
}

impl ExportJobs {
    /// Loads the saved jobs (marking interrupted ones paused) and, with a speech engine, starts the runner thread.
    /// Nothing runs until a job is queued: call [`ExportJobs::resume_all`] to continue the paused ones.
    pub fn start(deps: ExportDeps, settings: ExportSettings) -> AppResult<Self> {
        let ExportDeps { speech, reader, cache, decoder, exporter, store, clock, time_stretch } = deps;
        let engine_id = speech.as_ref().map(|speech| speech.engine.id().to_string());
        let mut registry = Registry::default();
        let mut interrupted = 0;
        for mut record in store.load_all()? {
            let was_active = record.export.status.is_active();
            if upgrade(&mut record, engine_id.as_deref()) {
                store.save(&record)?;
            }
            interrupted += usize::from(was_active);
            registry.jobs.insert(record.export.id.clone(), Job::new(record));
        }
        info!(service = NAME, jobs = registry.jobs.len(), interrupted, engine_id = engine_id.as_deref(), "export jobs loaded");

        let shared = Arc::new(Shared {
            registry: Mutex::new(registry),
            wake: Condvar::new(),
            store,
            exporter: exporter.clone(),
            reader: reader.clone(),
            clock,
            engine_id,
        });
        let Some(ExportSpeech { worker, engine }) = speech else {
            return Ok(Self { shared, thread: None });
        };
        let runner = ExportRunner::new(ExportRunnerDeps { worker, engine, reader, cache, decoder, exporter, time_stretch }, settings);
        let thread_shared = shared.clone();
        let thread = std::thread::Builder::new()
            .name(THREAD_NAME.to_string())
            .spawn(move || run_loop(&thread_shared, &runner))
            .map_err(|error| AppError::new(ErrorName::Internal).with_detail("cannot start the export runner thread").with_source(error))?;
        Ok(Self { shared, thread: Some(thread) })
    }

    /// Whether [`ExportJobs::enqueue`] would go on with an unfinished job instead of making a new one.
    pub fn continues(&self, new: &NewExport) -> bool {
        self.shared.lock().unfinished_like(new).is_some()
    }

    /// Queues a new job, or returns the unfinished job for the same file (document, voice, format, engine, speed and
    /// range); a paused one is queued again. The flag is true when the job is new.
    pub fn enqueue(&self, new: NewExport) -> AppResult<(AudioExport, bool)> {
        let mut registry = self.shared.lock();
        if let Some(existing) = registry.unfinished_like(&new) {
            let export = self.shared.requeue(&mut registry, &existing)?;
            drop(registry);
            self.shared.wake.notify_all();
            return Ok((self.shared.view(export), false));
        }

        let title = self.shared.book_title(&new.document_id)?;
        let created_at = self.shared.clock.now();
        let id = registry.new_id(created_at.timestamp());
        let export = AudioExport {
            id: id.clone(),
            document_id: new.document_id,
            voice_id: new.voice_id,
            format: new.format,
            speed: new.speed,
            engine_id: new.engine_id,
            range: new.range,
            range_label: new.range_label,
            title,
            status: ExportStatus::Queued,
            paused_by: None,
            stage: ExportStage::Parts,
            error: None,
            sentences_done: 0,
            sentences_total: new.sentences_total,
            sentences_left_out: 0,
            parts_done: 0,
            parts_total: new.parts_total,
            estimated_seconds_left: None,
            file_bytes: None,
            duration_seconds: None,
            location: None,
            waiting_for_engine: false,
            waiting_for_other_speech: false,
        };
        let record = ExportRecord {
            export: export.clone(),
            read_aloud: new.read_aloud,
            pauses: new.pauses,
            corrections: new.corrections,
            created_at,
            file: None,
            parts: Vec::new(),
            chapters: Vec::new(),
            source_samples: 0,
            sentences: Vec::new(),
            marked_parts: 0,
            text: Some(new.text),
        };
        self.shared.store.save(&record)?;
        info!(service = NAME, export_id = %id, doc_id = %export.document_id, voice_id = %export.voice_id, format = export.format.extension(), engine_id = %export.engine_id, speed_percent = export.speed.percent(), ranged = export.range.is_some(), sentences_total = export.sentences_total, parts_total = export.parts_total, "export job saved and queued");
        registry.jobs.insert(id.clone(), Job::new(record));
        registry.queue.push_back(id);
        drop(registry);
        self.shared.wake.notify_all();
        Ok((self.shared.view(export), true))
    }

    pub fn get(&self, id: &ExportId) -> Option<AudioExport> {
        self.shared.lock().jobs.get(id).map(|job| self.shared.view(job.record.export.clone()))
    }

    pub fn record(&self, id: &ExportId) -> Option<ExportRecord> {
        self.shared.lock().jobs.get(id).map(|job| job.record.clone())
    }

    /// One document's exports, newest first.
    pub fn list(&self, document_id: &DocumentId) -> Vec<AudioExport> {
        self.list_where(|export| export.document_id == *document_id)
    }

    /// Every export, newest first, also those of documents that were removed.
    pub fn list_all(&self) -> Vec<AudioExport> {
        self.list_where(|_| true)
    }

    /// Every record, for the storage numbers.
    pub fn records(&self) -> Vec<ExportRecord> {
        self.shared.lock().jobs.values().map(|job| job.record.clone()).collect()
    }

    fn list_where(&self, keep: impl Fn(&AudioExport) -> bool) -> Vec<AudioExport> {
        let registry = self.shared.lock();
        let mut exports: Vec<AudioExport> =
            registry.jobs.values().map(|job| &job.record.export).filter(|export| keep(export)).map(|export| self.shared.view(export.clone())).collect();
        exports.sort_by(|a, b| b.id.as_str().cmp(a.id.as_str()));
        exports
    }

    /// Pauses a queued or running job and returns it. A running job stops at its next sentence; its finished parts are
    /// kept and the part it was writing is dropped. A paused job only changes when the user pauses it (their pause
    /// isn't resumed by the system). Finished jobs are returned as they are.
    pub fn pause(&self, id: &ExportId, reason: PauseReason) -> AppResult<AudioExport> {
        let mut registry = self.shared.lock();
        let job = registry.find_mut(id)?;
        let previous = job.record.export.status;
        let user_takes_over = previous == ExportStatus::Paused && reason == PauseReason::User && job.record.export.paused_by != Some(reason);
        if !previous.is_active() && !user_takes_over {
            return Ok(self.shared.view(job.record.export.clone()));
        }
        pause_job(job, reason);
        self.shared.store.save(&job.record)?;
        let export = job.record.export.clone();
        registry.queue.retain(|queued| queued != id);
        info!(service = NAME, export_id = %id, previous = ?previous, reason = ?reason, parts_done = export.parts_done, "export paused and saved");
        Ok(self.shared.view(export))
    }

    /// Pauses every queued and running job (the system stops the work, or the engine is about to change).
    pub fn pause_all(&self, reason: PauseReason) -> AppResult<Vec<AudioExport>> {
        let mut registry = self.shared.lock();
        let mut paused = Vec::new();
        for job in registry.jobs.values_mut().filter(|job| job.record.export.status.is_active()) {
            pause_job(job, reason);
            self.shared.store.save(&job.record)?;
            paused.push(self.shared.view(job.record.export.clone()));
        }
        registry.queue.clear();
        info!(service = NAME, reason = ?reason, paused = paused.len(), "exports paused and saved");
        Ok(paused)
    }

    /// Queues again, oldest first, every job paused by the system or an engine switch (not the user's or a full disk's
    /// pauses), and returns the jobs that are now queued or running.
    pub fn resume_all(&self) -> AppResult<Vec<AudioExport>> {
        let mut registry = self.shared.lock();
        let mut paused: Vec<ExportId> = registry
            .jobs
            .values()
            .filter(|job| job.record.export.status == ExportStatus::Paused && job.record.export.paused_by.is_none_or(PauseReason::resumes_by_itself))
            .map(|job| job.record.export.id.clone())
            .collect();
        paused.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        for id in &paused {
            self.shared.requeue(&mut registry, id)?;
        }
        let mut active: Vec<AudioExport> = registry
            .jobs
            .values()
            .map(|job| &job.record.export)
            .filter(|export| export.status.is_active())
            .map(|export| self.shared.view(export.clone()))
            .collect();
        active.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
        drop(registry);
        self.shared.wake.notify_all();
        info!(service = NAME, resumed = paused.len(), active = active.len(), "paused exports queued again");
        Ok(active)
    }

    /// Queues one paused job again, whatever paused it (the user's "Continue"). Other jobs are returned as they are.
    pub fn resume(&self, id: &ExportId) -> AppResult<AudioExport> {
        let mut registry = self.shared.lock();
        let export = self.shared.requeue(&mut registry, id)?;
        drop(registry);
        self.shared.wake.notify_all();
        Ok(self.shared.view(export))
    }

    /// Cancels an unfinished job and returns its status afterwards (finished jobs are left as they are).
    /// A running job stops at its next sentence. Its parts are deleted.
    pub fn cancel(&self, id: &ExportId) -> AppResult<ExportStatus> {
        let mut registry = self.shared.lock();
        let job = registry.find_mut(id)?;
        let previous = job.record.export.status;
        if !previous.is_unfinished() {
            return Ok(previous);
        }
        self.shared.cancel_job(job);
        self.shared.store.save(&job.record)?;
        registry.queue.retain(|queued| queued != id);
        info!(service = NAME, export_id = %id, previous = ?previous, "export cancelled and saved");
        Ok(ExportStatus::Cancelled)
    }

    /// Deletes a finished, failed or cancelled job's record and, when it is in app storage, its file.
    pub fn delete(&self, id: &ExportId) -> AppResult<()> {
        let mut registry = self.shared.lock();
        let job = registry.find_mut(id)?;
        if job.record.export.status.is_unfinished() {
            return Err(AppError::new(ErrorName::RequestInvalid).with_detail(format!("export {id} is unfinished; cancel it first")));
        }
        let file = app_storage_path(&job.record);
        if let Some(path) = &file {
            self.shared.exporter.delete_file(path)?;
        }
        self.shared.store.delete(id)?;
        registry.jobs.remove(id);
        info!(service = NAME, export_id = %id, file_deleted = file.is_some(), "export deleted");
        Ok(())
    }

    /// Records that the shell moved a done export's file to shared storage; the core keeps only the handle.
    pub fn mark_saved(&self, id: &ExportId, uri: String) -> AppResult<AudioExport> {
        let mut registry = self.shared.lock();
        let job = registry.find_mut(id)?;
        if job.record.export.status != ExportStatus::Done {
            return Err(AppError::new(ErrorName::ExportNotReady).with_detail(format!("export {id} is {:?}", job.record.export.status)));
        }
        job.record.export.location = Some(ExportLocation::Shared { uri });
        job.record.file = None;
        self.shared.store.save(&job.record)?;
        info!(service = NAME, export_id = %id, "export marked as moved to shared storage");
        Ok(self.shared.view(job.record.export.clone()))
    }

    /// Gives the unfinished exports of a book that was renamed its new name, which their files get when they are put together. A file that is finished,
    /// or being put together now, keeps the old one. Returns how many were renamed.
    pub fn rename_document(&self, document_id: &DocumentId) -> AppResult<usize> {
        let mut registry = self.shared.lock();
        let title = self.shared.book_title(document_id)?;
        let mut renamed = 0;
        for job in registry.jobs.values_mut().filter(|job| job.record.export.document_id == *document_id) {
            let export = &mut job.record.export;
            let is_being_joined = export.status == ExportStatus::Running && export.stage == ExportStage::Assemble;
            if !export.status.is_unfinished() || is_being_joined {
                continue;
            }
            export.title.clone_from(&title);
            self.shared.save(&job.record);
            renamed += 1;
        }
        info!(service = NAME, doc_id = %document_id, renamed, "exports of a renamed document updated");
        Ok(renamed)
    }

    /// For a document being deleted: cancels and drops its unfinished jobs (parts deleted), and deletes its finished
    /// ones (record and file) only when `delete_finished`; else they stay listed under their title.
    pub fn purge_document(&self, document_id: &DocumentId, delete_finished: bool) -> AppResult<PurgedExports> {
        let mut registry = self.shared.lock();
        let ids: Vec<ExportId> =
            registry.jobs.values().filter(|job| job.record.export.document_id == *document_id).map(|job| job.record.export.id.clone()).collect();
        let mut purged = PurgedExports::default();
        for id in ids {
            let job = registry.find_mut(&id)?;
            if job.record.export.status.is_unfinished() {
                let running = job.record.export.status == ExportStatus::Running;
                self.shared.cancel_job(job);
                purged.cancelled += 1;
                if running {
                    // Saved, so a crash before the run stops can't bring it back as resumable.
                    job.forget_when_stopped = true;
                    self.shared.store.save(&job.record)?;
                    continue;
                }
            } else if !delete_finished {
                purged.kept += 1;
                continue;
            } else {
                if let Some(path) = app_storage_path(&job.record) {
                    self.shared.exporter.delete_file(&path)?;
                }
                purged.deleted += 1;
            }
            self.shared.store.delete(&id)?;
            registry.jobs.remove(&id);
            registry.queue.retain(|queued| *queued != id);
        }
        info!(service = NAME, doc_id = %document_id, cancelled = purged.cancelled, deleted = purged.deleted, kept = purged.kept, "document exports purged");
        Ok(purged)
    }
}

impl Drop for ExportJobs {
    /// Stops the runner; a running export is paused, so it continues at its next unfinished part after a restart.
    fn drop(&mut self) {
        let mut registry = self.shared.lock();
        registry.shutdown = true;
        for job in registry.jobs.values() {
            job.stop.store(true, Ordering::SeqCst);
        }
        drop(registry);
        self.shared.wake.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Brings a loaded record up to date; true when it changed. Records saved before v0.2 have no engine (the one engine
/// that made them is the loaded one) and no pause reason; a done 1.x record has its file in app storage.
fn upgrade(record: &mut ExportRecord, engine_id: Option<&str>) -> bool {
    let mut changed = false;
    let export = &mut record.export;
    if export.engine_id.is_empty()
        && let Some(engine_id) = engine_id
    {
        export.engine_id = engine_id.to_string();
        changed = true;
    }
    if export.status.is_active() {
        export.status = ExportStatus::Paused;
        export.paused_by = Some(PauseReason::System);
        export.estimated_seconds_left = None;
        changed = true;
    }
    if export.status == ExportStatus::Paused && export.paused_by.is_none() {
        export.paused_by = Some(PauseReason::System);
        changed = true;
    }
    if export.status == ExportStatus::Done
        && export.location.is_none()
        && let Some(path) = &record.file
    {
        export.location = Some(ExportLocation::AppStorage { path: path.clone() });
        changed = true;
    }
    changed
}

fn pause_job(job: &mut Job, reason: PauseReason) {
    job.stop.store(true, Ordering::SeqCst);
    job.record.export.status = ExportStatus::Paused;
    job.record.export.paused_by = Some(reason);
    job.record.export.estimated_seconds_left = None;
}

fn app_storage_path(record: &ExportRecord) -> Option<std::path::PathBuf> {
    match &record.export.location {
        Some(ExportLocation::AppStorage { path }) => Some(path.clone()),
        Some(ExportLocation::Shared { .. }) => None,
        None => record.file.clone(),
    }
}

impl Registry {
    /// Sorts by creation: seconds, then a per-process counter; the random tail keeps ids unique across restarts.
    fn new_id(&mut self, created_seconds: i64) -> ExportId {
        self.next_number += 1;
        let random = RandomState::new().hash_one(self.next_number) as u32;
        ExportId::new(format!("{created_seconds:010x}{:06x}{random:08x}", self.next_number))
    }

    /// The unfinished job that writes the same file.
    fn unfinished_like(&self, new: &NewExport) -> Option<ExportId> {
        let wanted = TargetKey::of_new(new);
        let same_file = |job: &&Job| job.record.export.status.is_unfinished() && TargetKey::of(&job.record.export) == wanted;
        self.jobs.values().find(same_file).map(|job| job.record.export.id.clone())
    }

    fn find_mut(&mut self, id: &ExportId) -> AppResult<&mut Job> {
        self.jobs.get_mut(id).ok_or_else(|| AppError::new(ErrorName::ExportNotFound).with_detail(format!("export {id}")))
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Registry> {
        lock(&self.registry)
    }

    /// The book's name now. Read with the registry locked, so that no export starts with a name that a rename has just replaced: either
    /// the rename has written the name before this, or it finds the export after it.
    fn book_title(&self, id: &DocumentId) -> AppResult<String> {
        self.reader.find_summary(id)?.map(|summary| summary.title).ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))
    }

    /// The export as callers see it: whether it waits, and what for, is worked out here.
    fn view(&self, mut export: AudioExport) -> AudioExport {
        export.waiting_for_other_speech &= export.status == ExportStatus::Running;
        export.waiting_for_engine = export.status == ExportStatus::Queued && self.engine_id.as_deref() != Some(export.engine_id.as_str());
        export
    }

    /// Queues a paused job again with a fresh stop flag; queued and running jobs are returned as they are.
    fn requeue(&self, registry: &mut Registry, id: &ExportId) -> AppResult<AudioExport> {
        let job = registry.find_mut(id)?;
        if job.record.export.status != ExportStatus::Paused {
            return Ok(job.record.export.clone());
        }
        job.record.export.status = ExportStatus::Queued;
        job.record.export.paused_by = None;
        job.record.export.error = None;
        job.stop = Arc::default();
        job.out_of_space = false;
        self.store.save(&job.record)?;
        let export = job.record.export.clone();
        registry.queue.push_back(id.clone());
        info!(service = NAME, export_id = %id, parts_done = export.parts_done, parts_total = export.parts_total, stage = ?export.stage, "export queued again and saved");
        Ok(export)
    }

    /// Marks an unfinished job cancelled; a running one deletes its parts when its run stops.
    fn cancel_job(&self, job: &mut Job) {
        let previous = job.record.export.status;
        job.stop.store(true, Ordering::SeqCst);
        job.record.export.status = ExportStatus::Cancelled;
        job.record.export.paused_by = None;
        job.record.export.estimated_seconds_left = None;
        if previous != ExportStatus::Running {
            self.discard_parts(&mut job.record);
        }
    }

    /// Waits for the oldest queued job of the loaded engine and marks it running. `None` once the registry shuts down.
    fn claim_next(&self) -> Option<Claimed> {
        let mut registry = self.lock();
        loop {
            if registry.shutdown {
                return None;
            }
            let Registry { jobs, queue, .. } = &mut *registry;
            queue.retain(|id| jobs.get(id).is_some_and(|job| job.record.export.status == ExportStatus::Queued));
            let runnable = queue.iter().position(|id| jobs.get(id).is_some_and(|job| self.engine_id.as_deref() == Some(job.record.export.engine_id.as_str())));
            let Some(position) = runnable else {
                registry = self.wake.wait(registry).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            let Some(id) = queue.remove(position) else { continue };
            let Some(job) = jobs.get_mut(&id) else { continue };
            job.record.export.status = ExportStatus::Running;
            job.record.export.waiting_for_other_speech = false;
            self.save(&job.record);
            return Some(Claimed { record: job.record.clone(), stop: job.stop.clone() });
        }
    }

    fn update_progress(&self, id: &ExportId, progress: Progress) {
        let mut registry = self.lock();
        let Some(job) = registry.jobs.get_mut(id) else { return };
        if job.record.export.status != ExportStatus::Running {
            return;
        }
        job.record.export.sentences_done = progress.sentences_done;
        job.record.export.estimated_seconds_left = progress.estimated_seconds_left;
        job.record.export.waiting_for_other_speech = false;
        if progress.checkpoint {
            self.save_or_stop(job);
        }
    }

    fn mark_waiting(&self, id: &ExportId) {
        let mut registry = self.lock();
        let Some(job) = registry.jobs.get_mut(id) else { return };
        if !std::mem::replace(&mut job.record.export.waiting_for_other_speech, true) {
            info!(service = NAME, export_id = %id, sentences_done = job.record.export.sentences_done, "export waits, other speech goes first");
        }
    }

    /// The book was cleaned again, and `carried` is the export for its new text. What the person did to the job meanwhile stays.
    fn carry_over(&self, id: &ExportId, carried: &ExportRecord) {
        let mut registry = self.lock();
        let Some(job) = registry.jobs.get_mut(id) else { return };
        let starts_again = carried.parts.is_empty() && !job.record.parts.is_empty();
        if starts_again {
            self.discard_parts(&mut job.record);
        }
        let AudioExport { range, stage, sentences_done, sentences_total, sentences_left_out, parts_done, parts_total, .. } = carried.export;
        let export = &mut job.record.export;
        (export.range, export.stage, export.sentences_left_out) = (range, stage, sentences_left_out);
        (export.sentences_done, export.sentences_total, export.parts_done, export.parts_total) = (sentences_done, sentences_total, parts_done, parts_total);
        job.record.sentences.clone_from(&carried.sentences);
        job.record.text.clone_from(&carried.text);
        self.save_or_stop(job);
        info!(service = NAME, export_id = %id, starts_again, sentences_total, parts_done, parts_total, "export goes on with the book's new text");
    }

    /// Kept even when the job was paused meanwhile: the part is complete, so a resume can skip it.
    fn record_part(&self, id: &ExportId, finished: FinishedPart) {
        let mut registry = self.lock();
        let Some(job) = registry.jobs.get_mut(id) else { return };
        job.record.parts.push(finished.part);
        job.record.chapters.extend(finished.chapters);
        job.record.sentences.extend(finished.sentences);
        job.record.marked_parts += 1;
        job.record.source_samples = finished.source_samples;
        job.record.export.sentences_left_out = finished.sentences_left_out;
        job.record.export.parts_done = u32::try_from(job.record.parts.len()).unwrap_or(u32::MAX);
        self.save_or_stop(job);
    }

    fn mark_assembling(&self, id: &ExportId) -> Option<String> {
        let mut registry = self.lock();
        let job = registry.jobs.get_mut(id)?;
        job.record.export.stage = ExportStage::Assemble;
        self.save_or_stop(job);
        Some(job.record.export.title.clone())
    }

    /// A full disk while saving the record stops the run, which then pauses for space.
    fn save_or_stop(&self, job: &mut Job) {
        if self.save(&job.record) == Some(ErrorName::StorageFull) {
            job.out_of_space = true;
            job.stop.store(true, Ordering::SeqCst);
        }
    }

    fn complete(&self, id: &ExportId, outcome: RunOutcome) {
        let mut registry = self.lock();
        let shutdown = registry.shutdown;
        // With 1.0 file names an older finished export can own the same path.
        let file_owned_elsewhere = match &outcome {
            RunOutcome::Done(FinishedFile { file, .. }) => {
                registry.jobs.values().any(|job| job.record.export.id != *id && app_storage_path(&job.record).as_ref() == Some(&file.path))
            }
            _ => false,
        };
        let Some(job) = registry.jobs.get_mut(id) else { return };
        let out_of_space = job.out_of_space;
        let forget = job.forget_when_stopped;
        let record = &mut job.record;
        record.export.estimated_seconds_left = None;
        match completion(record.export.status, outcome, out_of_space, shutdown) {
            Completion::StoppedAfterCancel(finished) => {
                if let Some(FinishedFile { file, .. }) = &finished
                    && !file_owned_elsewhere
                {
                    self.delete_unwanted_file(id, &file.path);
                }
                self.discard_parts(record);
                info!(service = NAME, export_id = %id, sentences_done = record.export.sentences_done, "export stopped after cancel");
            }
            Completion::Done(FinishedFile { file, duration_seconds }) => {
                record.export.status = ExportStatus::Done;
                record.export.paused_by = None;
                record.export.sentences_done = record.export.sentences_total;
                record.export.estimated_seconds_left = Some(0);
                record.export.file_bytes = Some(file.size_bytes);
                record.export.duration_seconds = Some(duration_seconds);
                record.export.location = Some(ExportLocation::AppStorage { path: file.path.clone() });
                record.file = Some(file.path);
                self.discard_parts(record);
                info!(service = NAME, export_id = %id, bytes = file.size_bytes, duration_seconds, "export done");
            }
            Completion::StoppedAfterPause => {
                info!(service = NAME, export_id = %id, status = ?record.export.status, parts_done = record.export.parts_done, "export stopped after pause");
            }
            Completion::PausedForSpace(Some(failure)) => {
                pause_for_space(record);
                warn!(service = NAME, export_id = %id, stage = ?record.export.stage, parts_done = record.export.parts_done, error = %failure, "export paused, out of space");
            }
            Completion::PausedForSpace(None) => {
                pause_for_space(record);
                warn!(service = NAME, export_id = %id, parts_done = record.export.parts_done, "export paused, out of space saving its record");
            }
            Completion::PausedByVoice(reason, failure) => {
                record.export.status = ExportStatus::Paused;
                record.export.paused_by = Some(reason);
                record.export.error = Some(failure.primary());
                warn!(service = NAME, export_id = %id, reason = ?reason, parts_done = record.export.parts_done, error = %failure, "export paused, the voice failed");
            }
            Completion::PausedByShutdown => {
                record.export.status = ExportStatus::Paused;
                record.export.paused_by = Some(PauseReason::System);
                info!(service = NAME, export_id = %id, parts_done = record.export.parts_done, "export paused by shutdown");
            }
            Completion::PausedUnasked => {
                record.export.status = ExportStatus::Paused;
                record.export.paused_by = Some(PauseReason::System);
                warn!(service = NAME, export_id = %id, "export stopped without a request; paused");
            }
            Completion::Failed(failure) => {
                record.export.status = ExportStatus::Failed;
                record.export.error = Some(failure.primary());
                self.discard_parts(record);
                error!(service = NAME, export_id = %id, error = %failure, cause = ?std::error::Error::source(&failure), "export failed");
            }
        }
        if forget {
            registry.jobs.remove(id);
            match self.store.delete(id) {
                Ok(()) => info!(service = NAME, export_id = %id, "purged export dropped after its run stopped"),
                Err(failure) => warn!(service = NAME, export_id = %id, error = %failure, "purged export record could not be deleted"),
            }
            return;
        }
        let record = record.clone();
        self.save(&record);
        if record.export.status == ExportStatus::Done {
            self.drop_replaced(&mut registry, &record.export);
        }
    }

    /// Parts are only needed to resume. A failed delete is logged; the files are found and removed by the next discard.
    fn discard_parts(&self, record: &mut ExportRecord) {
        let parts = record.parts.len();
        record.discard_parts();
        match self.exporter.discard_parts(&record.export.id) {
            Ok(()) => info!(service = NAME, export_id = %record.export.id, parts, "export parts deleted"),
            Err(failure) => warn!(service = NAME, export_id = %record.export.id, error = %failure, "export parts could not be deleted"),
        }
    }

    /// A finished file the job no longer owns (cancelled or purged during its last step).
    fn delete_unwanted_file(&self, id: &ExportId, path: &std::path::Path) {
        match self.exporter.delete_file(path) {
            Ok(()) => info!(service = NAME, export_id = %id, "export file of a cancelled job deleted"),
            Err(failure) => warn!(service = NAME, export_id = %id, error = %failure, "export file of a cancelled job could not be deleted"),
        }
    }

    /// An export of the same file replaces it, so older finished jobs for it go. One moved to shared storage is
    /// another file and stays.
    fn drop_replaced(&self, registry: &mut Registry, newest: &AudioExport) {
        let target = TargetKey::of(newest);
        let replaced: Vec<ExportId> = registry
            .jobs
            .values()
            .map(|job| &job.record.export)
            .filter(|export| export.id != newest.id && export.status == ExportStatus::Done && TargetKey::of(export) == target)
            .filter(|export| !matches!(export.location, Some(ExportLocation::Shared { .. })))
            .map(|export| export.id.clone())
            .collect();
        for id in replaced {
            registry.jobs.remove(&id);
            match self.store.delete(&id) {
                Ok(()) => info!(service = NAME, export_id = %id, replaced_by = %newest.id, "replaced export job deleted"),
                Err(failure) => warn!(service = NAME, export_id = %id, error = %failure, "replaced export job could not be deleted"),
            }
        }
    }

    /// For saves that can't fail a request: a failed one is logged (and retried at the next change).
    /// Returns the failure's primary name.
    fn save(&self, record: &ExportRecord) -> Option<ErrorName> {
        let failure = self.store.save(record).err()?;
        warn!(service = NAME, export_id = %record.export.id, status = ?record.export.status, error = %failure, "export job could not be saved");
        Some(failure.primary())
    }
}

/// What a run's end means for its export, decided in this order. Every pause keeps the finished parts, so nothing is made again.
#[derive(Debug)]
enum Completion {
    /// Cancelled while it ran: whatever it made (maybe a whole file) is thrown away.
    StoppedAfterCancel(Option<FinishedFile>),
    /// The file is complete, so a pause or shutdown that came during the last step changes nothing.
    Done(FinishedFile),
    /// Paused by request while it ran: the record already says so.
    StoppedAfterPause,
    /// The disk filled up (the error, or `None` when only saving the record failed).
    PausedForSpace(Option<AppError>),
    PausedByShutdown,
    /// Stopped although nobody asked; it can be resumed.
    PausedUnasked,
    PausedByVoice(PauseReason, AppError),
    Failed(AppError),
}

fn completion(status: ExportStatus, outcome: RunOutcome, out_of_space: bool, shutdown: bool) -> Completion {
    match outcome {
        RunOutcome::Done(finished) if status == ExportStatus::Cancelled => Completion::StoppedAfterCancel(Some(finished)),
        _ if status == ExportStatus::Cancelled => Completion::StoppedAfterCancel(None),
        RunOutcome::Done(finished) => Completion::Done(finished),
        _ if status != ExportStatus::Running => Completion::StoppedAfterPause,
        RunOutcome::Failed(failure) if failure.primary() == ErrorName::StorageFull => Completion::PausedForSpace(Some(failure)),
        RunOutcome::Stopped if out_of_space => Completion::PausedForSpace(None),
        _ if shutdown => Completion::PausedByShutdown,
        RunOutcome::Stopped => Completion::PausedUnasked,
        RunOutcome::Failed(failure) => match pause_of_voice(failure.primary()) {
            Some(reason) => Completion::PausedByVoice(reason, failure),
            None => Completion::Failed(failure),
        },
    }
}

/// Who continues an export that the voice ended: it goes on without the listener when the voice was gone, and the listener decides when it is
/// there and can't read the text.
const fn pause_of_voice(failure: ErrorName) -> Option<PauseReason> {
    match failure {
        ErrorName::SpeechEngineUnavailable => Some(PauseReason::EngineSwitch),
        ErrorName::SpeechSynthesisFailed => Some(PauseReason::User),
        _ => None,
    }
}

fn pause_for_space(record: &mut ExportRecord) {
    record.export.status = ExportStatus::Paused;
    record.export.paused_by = Some(PauseReason::StorageFull);
    record.export.error = Some(ErrorName::StorageFull);
}

/// Forwards the runner's reports to the registry.
struct JobReport<'a> {
    shared: &'a Shared,
    id: &'a ExportId,
}

impl RunReport for JobReport<'_> {
    fn progress(&mut self, progress: Progress) {
        self.shared.update_progress(self.id, progress);
    }

    fn waiting(&mut self) {
        self.shared.mark_waiting(self.id);
    }

    fn text_changed(&mut self, carried: &ExportRecord) {
        self.shared.carry_over(self.id, carried);
    }

    fn part_finished(&mut self, finished: FinishedPart) {
        self.shared.record_part(self.id, finished);
    }

    fn assembling(&mut self) -> Option<String> {
        self.shared.mark_assembling(self.id)
    }
}

fn run_loop(shared: &Shared, runner: &ExportRunner) {
    while let Some(claimed) = shared.claim_next() {
        let id = claimed.record.export.id.clone();
        let outcome = runner.run(&claimed.record, &claimed.stop, &mut JobReport { shared, id: &id });
        shared.complete(&id, outcome);
    }
}

#[cfg(test)]
mod completion_tests {
    use std::path::PathBuf;

    use lectrice_domain::ExportedFile;

    use super::*;

    fn done() -> RunOutcome {
        RunOutcome::Done(FinishedFile { file: ExportedFile { path: PathBuf::from("book.m4b"), size_bytes: 1 }, duration_seconds: 1 })
    }

    fn failed(name: ErrorName) -> RunOutcome {
        RunOutcome::Failed(AppError::new(name))
    }

    /// Every outcome against every state that changes the answer, in the order the rules apply.
    #[test]
    fn a_runs_end_maps_to_its_completion() {
        use ExportStatus::{Cancelled, Paused, Running};
        let cases: [(ExportStatus, RunOutcome, bool, bool, &str); 15] = [
            (Cancelled, done(), false, false, "StoppedAfterCancel(Some"),
            (Cancelled, RunOutcome::Stopped, true, true, "StoppedAfterCancel(None)"),
            (Paused, done(), false, true, "Done("),
            (Running, done(), true, true, "Done("),
            (Paused, failed(ErrorName::StorageFull), true, false, "StoppedAfterPause"),
            (Running, failed(ErrorName::StorageFull), false, true, "PausedForSpace(Some"),
            (Running, RunOutcome::Stopped, true, true, "PausedForSpace(None)"),
            (Running, RunOutcome::Stopped, false, true, "PausedByShutdown"),
            (Running, failed(ErrorName::Internal), false, true, "PausedByShutdown"),
            (Running, RunOutcome::Stopped, false, false, "PausedUnasked"),
            (Running, failed(ErrorName::Internal), false, false, "Failed("),
            (Running, failed(ErrorName::SpeechEngineUnavailable), false, false, "PausedByVoice(EngineSwitch"),
            (Running, failed(ErrorName::SpeechSynthesisFailed), false, false, "PausedByVoice(User"),
            (Running, failed(ErrorName::SpeechEngineUnavailable), false, true, "PausedByShutdown"),
            (Paused, failed(ErrorName::SpeechEngineUnavailable), false, false, "StoppedAfterPause"),
        ];
        for (status, outcome, out_of_space, shutdown, expected) in cases {
            let completion = format!("{:?}", completion(status, outcome, out_of_space, shutdown));
            assert!(completion.starts_with(expected), "{status:?}, out of space {out_of_space}, shutdown {shutdown}: {completion}");
        }
    }
}
