//! One export from start (or from its first unfinished part) to finish: sentences in playback order, cached clips
//! reused, the rest made by the speech worker at export priority and streamed straight into the part being written
//! (never into the cache). A baked-in speed goes through a time-stretcher between the clip and the part. Finished
//! parts are reported one by one, then joined into the book's file.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use lectrice_domain::audiobook::{MAP_FORMAT, MAP_VERSION};
use lectrice_domain::{
    AppError, AppResult, Audio, AudioCache, AudioDecoder, AudioExport, AudioExporter, AudioKey, ChapterMark, Document, DocumentReader, ErrorName, ExportFormat,
    ExportPart, ExportRecord, ExportSpeed, ExportTarget, ExportWriter, ExportedFile, LectriceMap, Sentence, SentenceId, SentenceMark, SpeechEngine,
    TimeStretch, TimeStretcher, VoiceId, export_file_stem, text_hash,
};
use tracing::{info, warn};

use super::carry_over::carry_over;
use super::jobs::ExportSettings;
use super::plan::{ExportPlan, ExportStep, PartPlan, PlanOptions, export_plan, spoken_chars};
use super::progress::{SynthesisRate, checkpoint, percent, time_spent};
use crate::speech::{CancelHandle, LeftOut, SpeechOutcome, SpeechPriority, SpeechWorker, SpokenWords, elapsed_ms};
use crate::units::MILLIS_PER_SECOND;

const NAME: &str = "ExportRunner";
/// Sentences asked for ahead of the encoder, so the worker never idles while a clip is being encoded.
const PIPELINE_DEPTH: usize = 4;
/// How often a wait for speech checks whether the export was stopped.
const STOP_POLL: Duration = Duration::from_millis(200);
/// Other speech has to go first for this long before the export says that it waits: taking turns with single sentences,
/// which a slow phone needs seconds for, is no waiting.
const WAITING_AFTER: Duration = if cfg!(test) { Duration::from_millis(300) } else { Duration::from_secs(10) };

pub(crate) struct ExportRunnerDeps {
    pub worker: Arc<SpeechWorker>,
    pub engine: Arc<dyn SpeechEngine>,
    pub reader: Arc<dyn DocumentReader>,
    pub cache: Arc<dyn AudioCache>,
    pub decoder: Arc<dyn AudioDecoder>,
    pub exporter: Arc<dyn AudioExporter>,
    /// `None` when the shell has none; exports are then refused any speed but 1x.
    pub time_stretch: Option<Arc<dyn TimeStretch>>,
}

pub(crate) struct ExportRunner {
    deps: ExportRunnerDeps,
    settings: ExportSettings,
}

#[derive(Debug)]
pub(crate) struct FinishedFile {
    pub file: ExportedFile,
    /// The file's listening length.
    pub duration_seconds: u32,
}

pub(crate) enum RunOutcome {
    Done(FinishedFile),
    /// Paused, cancelled or shut down; the job registry knows which.
    Stopped,
    Failed(AppError),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Progress {
    pub sentences_done: u32,
    pub estimated_seconds_left: Option<u32>,
    /// Another 5 % was reached: worth saving.
    pub checkpoint: bool,
}

/// A part as the runner hands it to the registry: the file, its chapter marks and the 1x samples written so far.
pub(crate) struct FinishedPart {
    pub part: ExportPart,
    pub chapters: Vec<ChapterMark>,
    pub sentences: Vec<SentenceMark>,
    pub source_samples: u64,
    /// Sentences left out so far, those of the parts before it included.
    pub sentences_left_out: u32,
}

/// What one part holds besides its audio.
struct WrittenPart {
    part: ExportPart,
    chapters: Vec<ChapterMark>,
    sentences: Vec<SentenceMark>,
}

/// What the finished file says about itself.
fn lectrice_map(run: &Run<'_>, sentences: Vec<SentenceMark>, duration_ms: u64) -> LectriceMap {
    let export = &run.record.export;
    LectriceMap {
        format: MAP_FORMAT.to_string(),
        version: MAP_VERSION,
        document_id: export.document_id.clone(),
        cleaner_version: run.document.cleaner_version,
        engine_id: export.engine_id.clone(),
        voice_id: export.voice_id.to_string(),
        speed_percent: export.speed.percent(),
        read_aloud: run.record.read_aloud,
        range: export.range,
        sample_rate: run.sample_rate,
        duration_ms,
        sentences,
    }
}

/// What the runner tells the job registry while it works.
pub(crate) trait RunReport {
    fn progress(&mut self, progress: Progress);
    /// The next sentence stands behind other speech; the next progress ends the wait.
    fn waiting(&mut self);
    /// The book was cleaned again since the export was made; the run goes on with `carried`.
    fn text_changed(&mut self, carried: &ExportRecord);
    /// Saved before the next part starts, so a restart continues after this part.
    fn part_finished(&mut self, finished: FinishedPart);
    /// Every part is written; joining them starts. Returns the book's name by now: it can change while the parts are made.
    fn assembling(&mut self) -> Option<String>;
}

enum Clip {
    Ready(Arc<Audio>),
    Silent,
    Pending(PendingSpeech),
}

/// A sentence asked of the speech worker. Dropping it withdraws the request, so an early return never leaves jobs queued.
struct PendingSpeech {
    receiver: Receiver<SpeechOutcome>,
    cancel: CancelHandle,
}

impl Drop for PendingSpeech {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

enum Prepared {
    Chapter(String),
    /// `mark` is the sentence's id and text hash, timed when its audio goes in.
    Sentence {
        clip: Clip,
        chars: u64,
        mark: (SentenceId, String),
        /// After its audio.
        pause_ms: u32,
    },
}

/// Counters across the whole run, including the parts finished before a resume.
struct RunState {
    started: Instant,
    /// What the files hold (fewer samples than the 1x audio when the speed is baked in).
    output_samples: u64,
    /// The 1x audio so far; chapter marks are timed from it, which avoids the stretcher's delay.
    source_samples: u64,
    sentences_done: u32,
    done_chars: u64,
    last_checkpoint: u64,
    rate: SynthesisRate,
    last_sentence_end: Instant,
    cached: u32,
    synthesized: u32,
    silent: u32,
    left_out: LeftOut,
}

/// What one run works on: the job, its document and plan, and where its output goes.
struct Run<'a> {
    record: &'a ExportRecord,
    document: &'a Document,
    plan: &'a ExportPlan<'a>,
    target: ExportTarget,
    sample_rate: u32,
}

impl ExportRunner {
    pub fn new(deps: ExportRunnerDeps, settings: ExportSettings) -> Self {
        Self { deps, settings }
    }

    pub fn run(&self, record: &ExportRecord, stop: &AtomicBool, report: &mut dyn RunReport) -> RunOutcome {
        match self.try_run(record, stop, report) {
            Ok(Some(finished)) => RunOutcome::Done(finished),
            Ok(None) => RunOutcome::Stopped,
            Err(error) => RunOutcome::Failed(error),
        }
    }

    /// `Ok(None)` when stopped.
    fn try_run(&self, record: &ExportRecord, stop: &AtomicBool, report: &mut dyn RunReport) -> AppResult<Option<FinishedFile>> {
        let document = self.deps.reader.find(&record.export.document_id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        let options = PlanOptions {
            read_aloud: record.read_aloud,
            max_sentences: self.settings.max_sentences,
            part_minutes: self.settings.part_minutes,
            range: record.export.range,
        };
        let carried = carry_over(record, &document, options);
        if let Some(carried) = &carried {
            report.text_changed(carried);
        }
        let record = carried.as_ref().unwrap_or(record);
        let export = &record.export;
        let plan = export_plan(&document, PlanOptions { range: export.range, ..options });
        let first_part = record.parts.len();
        if plan.sentences != export.sentences_total || first_part > plan.parts.len() {
            let detail = format!("the document changed since export {} started ({} sentences, was {})", export.id, plan.sentences, export.sentences_total);
            return Err(AppError::new(ErrorName::Internal).with_detail(detail));
        }
        if !export.speed.is_normal() && self.deps.time_stretch.is_none() {
            return Err(AppError::new(ErrorName::Internal).with_detail(format!("export {} needs a time-stretch and there is none", export.id)));
        }
        let chapters = plan.steps.len() - plan.sentences as usize;
        info!(service = NAME, export_id = %export.id, doc_id = %export.document_id, voice_id = %export.voice_id, format = export.format.extension(), engine_id = %export.engine_id, speed_percent = export.speed.percent(), ranged = export.range.is_some(), read_aloud = ?record.read_aloud, sentences = plan.sentences, chapters, spoken_chars = plan.spoken_chars, parts_total = plan.parts.len(), first_part, "export started");

        let run = Run { record, document: &document, plan: &plan, target: self.target(export, &document), sample_rate: self.deps.engine.sample_rate() };
        let finished = &plan.parts[..first_part];
        let output_samples: u64 = record.parts.iter().map(|part| part.samples).sum();
        let mut state = RunState {
            started: Instant::now(),
            output_samples,
            // Records saved before v0.2 have no count; they were all made at 1x.
            source_samples: if record.source_samples == 0 { output_samples } else { record.source_samples },
            sentences_done: finished.iter().map(|part| part.sentences).sum(),
            done_chars: finished.iter().map(|part| part.spoken_chars).sum(),
            last_checkpoint: 0,
            rate: SynthesisRate::default(),
            last_sentence_end: Instant::now(),
            cached: 0,
            synthesized: 0,
            silent: 0,
            left_out: LeftOut::after(export.sentences_left_out),
        };
        let mut parts = record.parts.clone();
        let mut chapter_marks = record.chapters.clone();
        let mut sentence_marks = record.sentences.clone();

        for (index, part_plan) in plan.parts.iter().enumerate().skip(first_part) {
            let part_index = u32::try_from(index).map_err(|_| AppError::new(ErrorName::Internal).with_detail("too many export parts"))?;
            let Some(written) = self.write_part(&run, part_plan, part_index, stop, &mut state, report)? else {
                return Ok(None);
            };
            let WrittenPart { part, chapters: marks, sentences } = written;
            info!(service = NAME, export_id = %export.id, part_index, samples = part.samples, chapters = marks.len(), sentences_done = state.sentences_done, elapsed_ms = elapsed_ms(state.started), "export part written");
            parts.push(part.clone());
            chapter_marks.extend(marks.iter().cloned());
            sentence_marks.extend(sentences.iter().cloned());
            let (source_samples, sentences_left_out) = (state.source_samples, state.left_out.count);
            report.part_finished(FinishedPart { part, chapters: marks, sentences, source_samples, sentences_left_out });
        }

        if state.output_samples == 0 && state.left_out.count > 0 {
            return Err(AppError::new(ErrorName::SpeechSynthesisFailed).with_detail("the voice could read none of the sentences"));
        }
        if state.output_samples == 0 {
            return Err(AppError::new(ErrorName::Internal).with_detail("the export has no audio (no sentence to speak)"));
        }
        if stop.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let title = report.assembling();
        let target = ExportTarget { title: file_title(title.as_deref(), &document, export.range_label.as_deref()), ..run.target.clone() };
        let mut file = self.deps.exporter.assemble(&target, &parts, &chapter_marks)?;
        let duration_ms = state.output_samples * MILLIS_PER_SECOND as u64 / u64::from(run.sample_rate.max(1));
        // The parts written in this run are all marked; parts from an earlier run only if that run recorded them.
        if export.format == ExportFormat::M4b && record.has_complete_map() {
            file.size_bytes += self.deps.exporter.attach_map(&file, &lectrice_map(&run, sentence_marks, duration_ms))?;
        } else if export.format == ExportFormat::M4b {
            info!(service = NAME, export_id = %export.id, "export resumed from parts made before sentence maps; no map");
        }
        info!(service = NAME, export_id = %export.id, path = %file.path.display(), bytes = file.size_bytes, parts = parts.len(), chapters = chapter_marks.len(), cached = state.cached, synthesized = state.synthesized, left_out = state.left_out.count, elapsed_ms = elapsed_ms(state.started), "export file written");
        let duration_seconds = u32::try_from(duration_ms.div_ceil(MILLIS_PER_SECOND as u64)).unwrap_or(u32::MAX);
        Ok(Some(FinishedFile { file, duration_seconds }))
    }

    /// `Ok(None)` when stopped; the unfinished part is dropped, which abandons it.
    fn write_part(
        &self,
        run: &Run<'_>,
        part: &PartPlan,
        part_index: u32,
        stop: &AtomicBool,
        state: &mut RunState,
        report: &mut dyn RunReport,
    ) -> AppResult<Option<WrittenPart>> {
        let export = &run.record.export;
        let mut writer = PartWriter {
            writer: self.deps.exporter.begin_part(&run.target, part_index, run.sample_rate)?,
            stretcher: self.stretcher(export.speed, run.sample_rate),
            sample_rate: run.sample_rate,
        };
        // Marks are timed from what the earlier parts really hold, so a stretcher's small error per part never adds up.
        let part_start = PartStart { output_samples: state.output_samples, source_samples: state.source_samples };
        let mut marks = Vec::new();
        let mut sentences = Vec::new();
        let mut window: VecDeque<Prepared> = VecDeque::new();
        let mut steps = run.plan.steps[part.steps.clone()].iter();

        loop {
            while window.len() < PIPELINE_DEPTH {
                let Some(step) = steps.next() else { break };
                window.push_back(self.prepare(run.document, run.record, step));
            }
            let Some(prepared) = window.pop_front() else { break };
            if stop.load(Ordering::SeqCst) {
                return Ok(None);
            }
            let (clip, chars, (sentence_id, hash), pause_ms) = match prepared {
                Prepared::Chapter(title) => {
                    marks.push(ChapterMark { title, start_ms: part_start.mark_ms(state.source_samples, run.sample_rate, export.speed) });
                    continue;
                }
                Prepared::Sentence { clip, chars, mark, pause_ms } => (clip, chars, mark, pause_ms),
            };
            let mut began = None;
            match receive(clip, stop, state, report)? {
                Received::Stopped => return Ok(None),
                Received::Silent => {}
                Received::LeftOut => {
                    warn!(service = NAME, export_id = %export.id, sentence_id = sentence_id.0, left_out = state.left_out.count, "sentence left out, the voice can't read it")
                }
                Received::Audio { audio, synthesis_began } => {
                    began = synthesis_began;
                    sentences.push(SentenceMark(sentence_id, hash, part_start.mark_ms(state.source_samples, run.sample_rate, export.speed)));
                    // The pause goes with the sentence before it, so a chapter begins with its title.
                    let heard = run.record.pauses.finish(Arc::unwrap_or_clone(audio), pause_ms);
                    state.output_samples += writer.append(&heard)?;
                    state.source_samples += heard.samples.len() as u64;
                }
            }

            state.sentences_done += 1;
            state.done_chars += chars;
            let sentence_end = Instant::now();
            if let Some(began) = began {
                state.rate.record(chars, time_spent(state.last_sentence_end, began, sentence_end));
            }
            state.last_sentence_end = sentence_end;
            let total = run.plan.sentences;
            let reached = checkpoint(state.sentences_done, total);
            let progress = Progress {
                sentences_done: state.sentences_done,
                estimated_seconds_left: state.rate.seconds_left(run.plan.spoken_chars.saturating_sub(state.done_chars)),
                checkpoint: reached > state.last_checkpoint,
            };
            if progress.checkpoint {
                state.last_checkpoint = reached;
                info!(service = NAME, export_id = %export.id, sentences_done = state.sentences_done, sentences_total = total, percent = percent(state.sentences_done, total), cached = state.cached, synthesized = state.synthesized, silent = state.silent, audio_seconds = state.source_samples as f64 / f64::from(run.sample_rate.max(1)), estimated_seconds_left = progress.estimated_seconds_left, elapsed_ms = elapsed_ms(state.started), "export progress");
            }
            report.progress(progress);
        }

        if stop.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let (part, flushed) = writer.finish()?;
        state.output_samples += flushed;
        Ok(Some(WrittenPart { part, chapters: marks, sentences }))
    }

    /// No stretcher at 1x, so the output is the clips' samples unchanged. A new one per part: a part is a whole stream.
    fn stretcher(&self, speed: ExportSpeed, sample_rate: u32) -> Option<Box<dyn TimeStretcher>> {
        if speed.is_normal() {
            return None;
        }
        self.deps.time_stretch.as_ref().map(|time_stretch| time_stretch.stretcher(sample_rate, speed))
    }

    fn target(&self, export: &AudioExport, document: &Document) -> ExportTarget {
        let short_names = self.settings.short_file_names;
        ExportTarget {
            export_id: export.id.clone(),
            document_id: export.document_id.clone(),
            voice_id: export.voice_id.clone(),
            format: export.format,
            engine_id: export.engine_id.clone(),
            speed: export.speed,
            range: export.range,
            file_stem: export_file_stem(&export.voice_id, &export.engine_id, export.speed, export.range, short_names),
            title: file_title(Some(&export.title), document, export.range_label.as_deref()),
            artist: voice_name(self.deps.engine.as_ref(), &export.voice_id),
        }
    }

    fn prepare(&self, document: &Document, record: &ExportRecord, step: &ExportStep<'_>) -> Prepared {
        match step {
            ExportStep::Chapter(title) => Prepared::Chapter(title.clone()),
            ExportStep::Sentence(sentence, pause) => Prepared::Sentence {
                clip: self.clip(document, record, sentence),
                chars: spoken_chars(sentence),
                mark: (sentence.id, text_hash(sentence.spoken_text())),
                pause_ms: pause.map_or(0, |kind| record.pauses.added_ms(kind)),
            },
        }
    }

    /// A cached clip, or a request to the speech worker. Sentences with nothing to say (e.g. only a URL) add no audio.
    fn clip(&self, document: &Document, record: &ExportRecord, sentence: &Sentence) -> Clip {
        if sentence.is_silent() {
            return Clip::Silent;
        }
        let scope = AudioKey {
            document_id: document.id.clone(),
            cleaner_version: document.cleaner_version,
            engine_id: self.deps.engine.id().to_string(),
            voice_id: record.export.voice_id.clone(),
            sentence_id: sentence.id,
            correction: None,
        };
        let words = SpokenWords::of(sentence, &scope, &record.corrections);
        if let Some(audio) = self.cached(&words.key) {
            return Clip::Ready(Arc::new(audio));
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancel = self.deps.worker.submit_with(words.job(SpeechPriority::Export), move |outcome| {
            let _ = sender.send(outcome);
        });
        Clip::Pending(PendingSpeech { receiver, cancel })
    }

    /// A cache that can't be read only costs a re-synthesis.
    fn cached(&self, key: &AudioKey) -> Option<Audio> {
        let bytes = match self.deps.cache.get(key) {
            Ok(bytes) => bytes?,
            Err(error) => {
                warn!(service = NAME, doc_id = %key.document_id, sentence_id = key.sentence_id.0, error = %error, "cached clip unreadable, synthesizing it");
                return None;
            }
        };
        match self.deps.decoder.decode(&bytes) {
            Ok(audio) => Some(audio),
            Err(error) => {
                warn!(service = NAME, doc_id = %key.document_id, sentence_id = key.sentence_id.0, error = %error, "cached clip undecodable, synthesizing it");
                None
            }
        }
    }
}

/// The title tag: the export's name for the book (records saved before v0.2 have none) and what part of it the file holds.
fn file_title(book_title: Option<&str>, document: &Document, range_label: Option<&str>) -> String {
    let book_title = book_title.filter(|title| !title.is_empty()).unwrap_or(&document.title);
    range_label.map_or_else(|| book_title.to_string(), |label| format!("{book_title} ({label})"))
}

enum Received {
    /// `synthesis_began` is `None` for a clip that was in the cache.
    Audio {
        audio: Arc<Audio>,
        synthesis_began: Option<Instant>,
    },
    Silent,
    /// The voice can't read it.
    LeftOut,
    Stopped,
}

fn receive(clip: Clip, stop: &AtomicBool, state: &mut RunState, report: &mut dyn RunReport) -> AppResult<Received> {
    match clip {
        Clip::Silent => {
            state.silent += 1;
            Ok(Received::Silent)
        }
        Clip::Ready(audio) => {
            state.cached += 1;
            state.left_out.note_read();
            Ok(Received::Audio { audio, synthesis_began: None })
        }
        Clip::Pending(pending) => {
            let asked = Instant::now();
            loop {
                match pending.receiver.recv_timeout(STOP_POLL) {
                    Ok(Ok(audio)) => {
                        state.synthesized += 1;
                        state.left_out.note_read();
                        return Ok(Received::Audio { audio, synthesis_began: pending.cancel.began() });
                    }
                    Ok(Err(error)) => {
                        state.left_out.leave_out(error)?;
                        return Ok(Received::LeftOut);
                    }
                    Err(RecvTimeoutError::Timeout) if stop.load(Ordering::SeqCst) => return Ok(Received::Stopped),
                    Err(RecvTimeoutError::Timeout) if pending.cancel.began().is_none() && asked.elapsed() >= WAITING_AFTER => report.waiting(),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => {
                        return Err(AppError::new(ErrorName::Internal).with_detail("the speech worker dropped an export sentence"));
                    }
                }
            }
        }
    }
}

/// Where a part starts, in output samples (what the earlier parts hold) and in 1x samples.
struct PartStart {
    output_samples: u64,
    source_samples: u64,
}

impl PartStart {
    /// Where the 1x sample `source_samples` lands in the output: the earlier parts' real length, plus this part's 1x
    /// audio so far ÷ speed (timed from the input, which avoids the stretcher's delay).
    fn mark_ms(&self, source_samples: u64, sample_rate: u32, speed: ExportSpeed) -> u64 {
        let in_part = source_samples.saturating_sub(self.source_samples) as f64 / f64::from(speed.as_factor());
        ((self.output_samples as f64 + in_part) * MILLIS_PER_SECOND / f64::from(sample_rate.max(1))).round() as u64
    }
}

/// The part being written, with its stretcher when the speed is baked in. Each call returns the samples it wrote.
struct PartWriter {
    writer: Box<dyn ExportWriter>,
    stretcher: Option<Box<dyn TimeStretcher>>,
    sample_rate: u32,
}

impl PartWriter {
    fn append(&mut self, audio: &Audio) -> AppResult<u64> {
        let Some(stretcher) = self.stretcher.as_mut() else {
            self.writer.append(audio)?;
            return Ok(audio.samples.len() as u64);
        };
        let mut stretched = Vec::with_capacity(audio.samples.len());
        stretcher.push(&audio.samples, &mut stretched);
        self.write(stretched)
    }

    fn write(&mut self, samples: Vec<f32>) -> AppResult<u64> {
        if samples.is_empty() {
            return Ok(0);
        }
        let written = samples.len() as u64;
        self.writer.append(&Audio { samples, sample_rate: self.sample_rate })?;
        Ok(written)
    }

    /// Drains the stretcher into the part, then finishes it. Returns the part and the samples the drain added.
    fn finish(mut self) -> AppResult<(ExportPart, u64)> {
        let mut flushed = 0;
        if let Some(mut stretcher) = self.stretcher.take() {
            let mut rest = Vec::new();
            stretcher.flush(&mut rest);
            flushed = self.write(rest)?;
        }
        Ok((self.writer.finish()?, flushed))
    }
}

/// The voice's display name ("Heart"), or its id if the engine doesn't know it.
pub(crate) fn voice_name(engine: &dyn SpeechEngine, voice_id: &VoiceId) -> String {
    engine.voices().into_iter().find(|voice| voice.id == *voice_id).map_or_else(|| voice_id.to_string(), |voice| voice.name)
}
