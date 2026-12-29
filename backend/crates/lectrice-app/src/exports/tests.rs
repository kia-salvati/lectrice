//! The export job state machine with fakes: queued → running → done, pause and resume by parts, cancel, failure,
//! restart, reuse of cached clips.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use lectrice_domain::{
    AudioCache, AudioEncoder, AudioExport, AudioKey, Block, BlockKind, CorrectionStore, Corrections, DiskSpace, Document, DocumentId, DocumentMeta,
    DocumentWriter, ErrorName, ExportFormat, ExportId, ExportLocation, ExportRange, ExportRecord, ExportRecordStore, ExportSpeed, ExportStage, ExportStatus,
    PageLabel, PauseReason, PauseStyle, ReadAloud, Sentence, SentenceId, SentenceMark, SpeechRequest, TocEntry, VoiceId,
};

use super::fakes::{CountingDecoder, Event, FakeExporter, MemoryRecordStore, ShorteningStretch};
use super::*;
use crate::documents::fakes::{Library, at, id_for};
use crate::speech::fakes::{CountingEncoder, ENGINE_ID, GatedEngine, MemoryCache, SAMPLE_RATE};
use crate::speech::{ListenerPosition, ReadAhead, ReadAheadDeps, ReadAheadSettings, SpeechJob, SpeechPriority, SpeechWorker};
use crate::{RequestContext, UseCase};

const WAIT_LIMIT: Duration = Duration::from_secs(5);
/// `GatedEngine` makes 100 samples per character.
const SAMPLES_PER_CHAR: usize = 100;
/// The fake book's playback order with `readSkipped` off: heading, two sentences, the code cue.
const SPOKEN: [&str; 4] = ["Intro", "One.", "Two.", "Code example."];

struct Setup {
    library: Library,
    engine: Arc<GatedEngine>,
    cache: Arc<MemoryCache>,
    exporter: Arc<FakeExporter>,
    store: Arc<MemoryRecordStore>,
    stretch: Arc<ShorteningStretch>,
    worker: Arc<SpeechWorker>,
    jobs: Arc<ExportJobs>,
    start: StartAudioExport,
    estimate: EstimateAudioExport,
}

/// Every sentence is a part of its own: the fake book becomes four parts, the first opened by the "Intro" mark.
const ONE_SENTENCE_PARTS: ExportSettings = ExportSettings { max_sentences: None, part_minutes: 0, short_file_names: false };

fn setup() -> Setup {
    setup_with(GatedEngine::open(), Arc::default())
}

fn setup_with(engine: GatedEngine, store: Arc<MemoryRecordStore>) -> Setup {
    setup_with_settings(engine, store, ExportSettings::default())
}

fn setup_with_settings(engine: GatedEngine, store: Arc<MemoryRecordStore>, settings: ExportSettings) -> Setup {
    let library = Library::new(1);
    let engine = Arc::new(engine);
    let cache = Arc::new(MemoryCache::default());
    let exporter = Arc::new(FakeExporter::default());
    let stretch = Arc::new(ShorteningStretch::default());
    let worker = Arc::new(SpeechWorker::start(engine.clone()).unwrap());
    let deps = ExportDeps {
        speech: Some(ExportSpeech { worker: worker.clone(), engine: engine.clone() }),
        reader: library.reader(),
        cache: cache.clone(),
        decoder: Arc::new(CountingDecoder),
        exporter: exporter.clone(),
        store: store.clone(),
        clock: library.clock(),
        time_stretch: Some(stretch.clone()),
    };
    let jobs = Arc::new(ExportJobs::start(deps, settings).unwrap());
    let start_deps = StartAudioExportDeps {
        jobs: jobs.clone(),
        engine: engine.clone(),
        reader: library.reader(),
        exporter: exporter.clone(),
        time_stretch: Some(stretch.clone()),
        corrections: library.corrections.clone(),
    };
    let start = StartAudioExport::new(start_deps, settings);
    let estimate = EstimateAudioExport::new(engine.clone(), library.reader(), cache.clone(), library.corrections.clone(), settings);
    Setup { library, engine, cache, exporter, store, stretch, worker, jobs, start, estimate }
}

fn ctx() -> RequestContext {
    RequestContext::new("test")
}

fn args(document_id: &DocumentId, format: ExportFormat) -> StartAudioExportArgs {
    StartAudioExportArgs {
        document_id: document_id.clone(),
        voice_id: VoiceId::new("af_heart"),
        format,
        read_aloud: ReadAloud::default(),
        pauses: PauseStyle::Short,
        speed: ExportSpeed::NORMAL,
        engine_id: None,
        range: None,
        range_label: None,
    }
}

fn start(setup: &Setup, document_id: &DocumentId, format: ExportFormat) -> lectrice_domain::AppResult<AudioExport> {
    setup.start.run(&ctx(), args(document_id, format))
}

fn speed(percent: u16) -> ExportSpeed {
    ExportSpeed::from_percent(percent).unwrap()
}

fn wait_for(what: &str, mut condition: impl FnMut() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < WAIT_LIMIT, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_for_status(setup: &Setup, id: &ExportId, status: ExportStatus) -> AudioExport {
    wait_for(&format!("{status:?}"), || setup.jobs.get(id).is_some_and(|export| export.status == status));
    setup.jobs.get(id).unwrap()
}

fn appended_for(texts: &[&str]) -> Vec<Event> {
    texts.iter().map(|text| Event::Append(text.len() * SAMPLES_PER_CHAR)).collect()
}

fn key_of(id: &DocumentId, sentence: u32) -> AudioKey {
    AudioKey {
        document_id: id.clone(),
        cleaner_version: 1,
        engine_id: ENGINE_ID.into(),
        voice_id: VoiceId::new("af_heart"),
        sentence_id: SentenceId(sentence),
        correction: None,
    }
}

#[test]
fn a_job_goes_from_queued_to_done_and_streams_every_sentence_with_its_chapter() {
    let setup = setup();
    let id = setup.library.add_book();

    let queued = start(&setup, &id, ExportFormat::M4b).unwrap();
    assert_eq!((queued.status, queued.sentences_done, queued.sentences_total, queued.estimated_seconds_left), (ExportStatus::Queued, 0, 4, None));
    assert_eq!((queued.parts_done, queued.parts_total), (0, 1));

    let done = wait_for_status(&setup, &queued.id, ExportStatus::Done);
    assert_eq!((done.sentences_done, done.estimated_seconds_left, done.parts_done), (4, Some(0), 1));
    let mut expected = vec![Event::BeginPart { index: 0, sample_rate: SAMPLE_RATE }];
    expected.extend(appended_for(&SPOKEN));
    expected.push(Event::FinishPart(0));
    expected.push(Event::Assemble { title: "Fake Book".into(), artist: "Heart".into(), parts: vec![0], chapters: vec![("Intro".into(), 0)] });
    expected.push(Event::Discard);
    assert_eq!(setup.exporter.events(), expected);
    assert_eq!(setup.engine.spoken(), SPOKEN);
    assert_eq!(setup.cache.puts(), 0, "export audio goes to the encoder, not the cache");

    assert!(setup.stretch.speeds().is_empty(), "1x needs no stretcher");

    let saved = setup.store.get(&queued.id).unwrap();
    assert_eq!(saved.export, done);
    assert!(saved.parts.is_empty() && saved.chapters.is_empty(), "the parts are deleted once the file is made");
    assert!(saved.file.unwrap().ends_with("af_heart.fake-engine.100.m4b"));
    assert_eq!((done.file_bytes, done.title.as_str(), done.engine_id.as_str()), (Some(1), "Fake Book", ENGINE_ID));
    assert!(matches!(done.location, Some(ExportLocation::AppStorage { .. })));
    let download = GetAudioExportFile::new(setup.jobs.clone(), setup.library.reader(), setup.engine.clone()).run(&ctx(), queued.id).unwrap();
    assert_eq!((download.title.as_str(), download.voice_name.as_str(), download.format), ("Fake Book", "Heart", ExportFormat::M4b));

    // The file carries every spoken sentence, timed back to back from the 1x audio.
    let maps = setup.exporter.maps();
    assert_eq!(maps.len(), 1);
    let map = &maps[0];
    assert_eq!((map.document_id.clone(), map.speed_percent, map.engine_id.as_str(), map.sample_rate), (id, 100, ENGINE_ID, SAMPLE_RATE));
    let starts: Vec<u64> = map.sentences.iter().map(SentenceMark::start_ms).collect();
    let mut expected_start = 0;
    let mut expected_starts = Vec::new();
    for text in SPOKEN {
        expected_starts.push((expected_start as f64 * 1000.0 / f64::from(SAMPLE_RATE)).round() as u64);
        expected_start += (text.len() * SAMPLES_PER_CHAR) as u64;
    }
    assert_eq!(starts, expected_starts);
    assert_eq!(map.duration_ms, expected_start * 1000 / u64::from(SAMPLE_RATE));
    assert_eq!(done.duration_seconds, Some(u32::try_from(map.duration_ms.div_ceil(1000)).unwrap()), "the export says how long its file plays");
    assert_eq!(map.sentences[1].hash(), lectrice_domain::text_hash("One."));
    // What the exporter writes must pass the check a reader applies to any file's map.
    assert_eq!(map.check(), Ok(()));
}

/// W finding: cached sentences finish at once, so they must not make the time left look tiny.
#[test]
fn the_time_left_is_unknown_until_a_sentence_was_synthesized() {
    let setup = setup_with(GatedEngine::new("Two."), Arc::default());
    let id = setup.library.add_book();
    let cached = CountingEncoder.encode(&lectrice_domain::Audio { samples: vec![0.0; 777], sample_rate: SAMPLE_RATE }).unwrap();
    for sentence in [0, 1] {
        setup.cache.put(&key_of(&id, sentence), &cached).unwrap();
    }

    let export = start(&setup, &id, ExportFormat::Mp3).unwrap();
    setup.engine.wait_until_blocked();
    wait_for("the cached sentences", || setup.jobs.get(&export.id).is_some_and(|export| export.sentences_done == 2));

    assert_eq!(setup.jobs.get(&export.id).unwrap().estimated_seconds_left, None);
    setup.engine.release();
    assert_eq!(wait_for_status(&setup, &export.id, ExportStatus::Done).estimated_seconds_left, Some(0));
}

#[test]
fn cached_clips_are_reused_instead_of_synthesized() {
    let setup = setup();
    let id = setup.library.add_book();
    let cached = CountingEncoder.encode(&lectrice_domain::Audio { samples: vec![0.0; 777], sample_rate: SAMPLE_RATE }).unwrap();
    setup.cache.put(&key_of(&id, 1), &cached).unwrap();

    let export = start(&setup, &id, ExportFormat::Mp3).unwrap();
    wait_for_status(&setup, &export.id, ExportStatus::Done);

    assert_eq!(setup.engine.spoken(), ["Intro", "Two.", "Code example."]);
    assert!(setup.exporter.events().contains(&Event::Append(777)));
}

#[test]
fn read_skipped_exports_the_code_instead_of_its_cue() {
    let setup = setup();
    let id = setup.library.add_book();
    let export = setup
        .start
        .run(&ctx(), StartAudioExportArgs { read_aloud: ReadAloud { skipped_blocks: true, footnotes: false }, ..args(&id, ExportFormat::Mp3) })
        .unwrap();
    wait_for_status(&setup, &export.id, ExportStatus::Done);

    assert_eq!(setup.engine.spoken(), ["Intro", "One.", "Two.", "let x = 1;"]);
}

#[test]
fn cancelling_a_running_job_stops_it_without_waiting_for_the_engine() {
    let setup = setup_with(GatedEngine::new("Two."), Arc::default());
    let id = setup.library.add_book();
    let export = start(&setup, &id, ExportFormat::Mp3).unwrap();
    setup.engine.wait_until_blocked();
    wait_for("running", || setup.jobs.get(&export.id).unwrap().status == ExportStatus::Running);

    assert_eq!(CancelAudioExport::new(setup.jobs.clone()).run(&ctx(), export.id.clone()).unwrap(), ExportStatus::Cancelled);

    wait_for("the parts to be deleted", || setup.exporter.events().contains(&Event::Discard));
    assert!(setup.exporter.events().contains(&Event::Abandoned(0)));
    let cancelled = setup.jobs.get(&export.id).unwrap();
    assert_eq!((cancelled.status, cancelled.estimated_seconds_left), (ExportStatus::Cancelled, None));
    assert_eq!(setup.store.get(&export.id).unwrap().export.status, ExportStatus::Cancelled);
    setup.engine.release();
    let ticket = setup.worker.submit(SpeechJob { key: key_of(&id, 99), request: speech("after"), priority: SpeechPriority::Now });
    ticket.wait().unwrap();
    assert!(!setup.engine.spoken().contains(&"Code example.".to_string()), "queued export sentences were withdrawn");
    assert!(!setup.exporter.events().iter().any(|event| matches!(event, Event::Assemble { .. })));
}

/// Gated on "Two.", the third of four one-sentence parts: parts 0 and 1 are finished when the engine blocks.
fn paused_after_two_parts() -> (Setup, AudioExport) {
    let setup = setup_with_settings(GatedEngine::new("Two."), Arc::default(), ONE_SENTENCE_PARTS);
    let id = setup.library.add_book();
    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    assert_eq!(export.parts_total, 4);
    setup.engine.wait_until_blocked();

    let paused = PauseAudioExport::new(setup.jobs.clone()).run(&ctx(), PauseAudioExportArgs { id: export.id.clone(), reason: PauseReason::System }).unwrap();

    assert_eq!(paused.status, ExportStatus::Paused);
    wait_for("the open part to be abandoned", || setup.exporter.events().contains(&Event::Abandoned(2)));
    let saved = setup.store.get(&export.id).unwrap();
    assert_eq!((saved.export.status, saved.export.parts_done), (ExportStatus::Paused, 2));
    assert_eq!(saved.parts.iter().map(|part| part.index).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(saved.chapters.iter().map(|chapter| chapter.title.as_str()).collect::<Vec<_>>(), ["Intro"]);
    assert!(!setup.exporter.events().contains(&Event::Discard), "pausing keeps the parts");
    setup.engine.release();
    setup.exporter.clear();
    (setup, export)
}

#[test]
fn a_resumed_export_continues_at_the_first_unfinished_part() {
    let (setup, export) = paused_after_two_parts();

    let active = ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap();

    assert_eq!((active.len(), &active[0].id), (1, &export.id));
    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!((done.sentences_done, done.parts_done), (4, 4));
    let events = setup.exporter.events();
    assert_eq!(events[0], Event::BeginPart { index: 2, sample_rate: SAMPLE_RATE }, "{events:?}");
    let assembled = Event::Assemble { title: "Fake Book".into(), artist: "Heart".into(), parts: vec![0, 1, 2, 3], chapters: vec![("Intro".into(), 0)] };
    assert!(events.contains(&assembled), "{events:?}");
    assert_eq!(setup.engine.spoken().iter().filter(|text| text.as_str() == "One.").count(), 1, "finished parts are not made again");
}

/// A sentence for each text, all in one paragraph on page 1.
fn cleaned_again(book: &Document, texts: &[&str]) -> Document {
    let sentence = |(id, text): (u32, &&str)| Sentence { id: SentenceId(id), text: text.to_string(), page_index: 1, speech_text: None };
    let sentences = (0..).zip(texts).map(sentence).collect();
    let paragraph = book.blocks.iter().find(|block| block.kind == BlockKind::Paragraph).unwrap().clone();
    Document { cleaner_version: book.cleaner_version + 1, toc: Vec::new(), blocks: vec![Block { id: 0, sentences, ..paragraph }], ..book.clone() }
}

fn replace_text(setup: &Setup, newer: &Document) {
    setup.library.store.replace(newer, b"", &DocumentMeta::added(at(100)), &Some).unwrap();
}

/// Its sentences have other numbers then, and the finished parts may say what the book doesn't say any more.
#[test]
fn an_export_whose_book_was_cleaned_again_starts_again_with_the_new_text() {
    let (setup, export) = paused_after_two_parts();
    let book = setup.library.store.document(&export.document_id).unwrap();
    // As many sentences as before: the number of them alone doesn't tell.
    replace_text(&setup, &cleaned_again(&book, &["Intro", "One, and more.", "Two.", "Three."]));

    ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap();

    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!((done.sentences_done, done.parts_done, done.error), (4, 4, None));
    let events = setup.exporter.events();
    assert_eq!(events[..2], [Event::Discard, Event::BeginPart { index: 0, sample_rate: SAMPLE_RATE }]);
    let spoken = setup.engine.spoken();
    assert_eq!(spoken[spoken.len() - 4..], ["Intro", "One, and more.", "Two.", "Three."].map(String::from));
    let map = setup.exporter.maps().pop().unwrap();
    assert_eq!((map.cleaner_version, map.sentences.len()), (2, 4));
}

#[test]
fn an_export_whose_finished_parts_still_say_what_the_book_says_goes_on() {
    let (setup, export) = paused_after_two_parts();
    let book = setup.library.store.document(&export.document_id).unwrap();
    // A silent caption is new at the start, and the text after the finished parts has another sentence.
    let mut newer = cleaned_again(&book, &["1", "Intro", "One.", "Two.", "Three.", "Four."]);
    let mut caption = Block { kind: BlockKind::Caption, spoken: false, ..newer.blocks[0].clone() };
    caption.sentences.truncate(1);
    newer.blocks[0].sentences.remove(0);
    newer.blocks[0].id = 1;
    newer.blocks.insert(0, caption);
    replace_text(&setup, &newer);

    ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap();

    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!((done.sentences_done, done.parts_done, done.parts_total), (5, 5, 5));
    assert_eq!(setup.exporter.events()[0], Event::BeginPart { index: 2, sample_rate: SAMPLE_RATE }, "nothing is made twice");
    let map = setup.exporter.maps().pop().unwrap();
    assert_eq!(map.sentences.iter().map(|mark| mark.sentence_id().0).collect::<Vec<_>>(), [1, 2, 3, 4, 5], "and the numbers are the new ones");
}

/// By the same rule as the reading place: the first `Yes.` of the range is not the one before it.
#[test]
fn the_range_of_an_export_follows_its_text() {
    let setup = setup_with_settings(GatedEngine::new("Oil burns."), Arc::default(), ONE_SENTENCE_PARTS);
    let id = setup.library.add_book();
    let book = setup.library.store.document(&id).unwrap();
    replace_text(&setup, &cleaned_again(&book, &["Is it day?", "Yes.", "Is it late?", "Yes.", "Oil burns.", "No more."]));
    let range = ExportRange { from_sentence: SentenceId(3), to_sentence: SentenceId(4) };
    let export = start_with(&setup, StartAudioExportArgs { range: Some(range), ..args(&id, ExportFormat::M4b) });
    setup.engine.wait_until_blocked();
    PauseAudioExport::new(setup.jobs.clone()).run(&ctx(), PauseAudioExportArgs { id: export.id.clone(), reason: PauseReason::System }).unwrap();
    wait_for("the open part to be abandoned", || setup.exporter.events().contains(&Event::Abandoned(1)));
    setup.engine.release();

    let book = setup.library.store.document(&id).unwrap();
    replace_text(&setup, &cleaned_again(&book, &["Is it day?", "Yes.", "Is it late?", "Is it dark?", "Yes.", "Oil burns.", "No more."]));
    ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap();

    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
    let moved = ExportRange { from_sentence: SentenceId(4), to_sentence: SentenceId(5) };
    assert_eq!((done.range, done.sentences_done), (Some(moved), 2));
    let map = setup.exporter.maps().pop().unwrap();
    assert_eq!((map.range, map.sentences.iter().map(|mark| mark.sentence_id().0).collect::<Vec<_>>()), (Some(moved), vec![4, 5]));
    assert_eq!(setup.engine.spoken().iter().filter(|text| text.as_str() == "Yes.").count(), 1, "the finished part stays");
}

#[test]
fn starting_a_paused_export_again_continues_the_same_job() {
    let (setup, export) = paused_after_two_parts();

    let again = start(&setup, &export.document_id, ExportFormat::M4b).unwrap();

    assert_eq!((again.id.clone(), again.status), (export.id.clone(), ExportStatus::Queued));
    assert_eq!(wait_for_status(&setup, &export.id, ExportStatus::Done).parts_done, 4);
    assert_eq!(setup.exporter.events()[0], Event::BeginPart { index: 2, sample_rate: SAMPLE_RATE });
}

#[test]
fn cancelling_a_paused_export_deletes_its_parts() {
    let (setup, export) = paused_after_two_parts();

    assert_eq!(CancelAudioExport::new(setup.jobs.clone()).run(&ctx(), export.id.clone()).unwrap(), ExportStatus::Cancelled);

    assert_eq!(setup.exporter.events(), [Event::Discard]);
    let saved = setup.store.get(&export.id).unwrap();
    assert_eq!(saved.export.status, ExportStatus::Cancelled);
    assert!(saved.parts.is_empty());
    assert!(ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap().is_empty());
}

#[test]
fn a_shutdown_pauses_the_running_export_and_keeps_its_parts() {
    let setup = setup_with_settings(GatedEngine::new("Two."), Arc::default(), ONE_SENTENCE_PARTS);
    let id = setup.library.add_book();
    let export = start(&setup, &id, ExportFormat::Mp3).unwrap();
    setup.engine.wait_until_blocked();
    let Setup { jobs, start, store, engine, .. } = setup;

    drop(start);
    drop(jobs);

    let saved = store.get(&export.id).unwrap();
    assert_eq!((saved.export.status, saved.parts.len()), (ExportStatus::Paused, 2));
    engine.release();
}

#[test]
fn cancelling_a_queued_job_means_it_never_starts() {
    let setup = setup_with(GatedEngine::new("Intro"), Arc::default());
    let id = setup.library.add_book();
    let first = start(&setup, &id, ExportFormat::Mp3).unwrap();
    let second = start(&setup, &id, ExportFormat::M4b).unwrap();
    setup.engine.wait_until_blocked();

    assert_eq!(setup.jobs.get(&second.id).unwrap().status, ExportStatus::Queued);
    CancelAudioExport::new(setup.jobs.clone()).run(&ctx(), second.id.clone()).unwrap();
    setup.engine.release();

    wait_for_status(&setup, &first.id, ExportStatus::Done);
    assert_eq!(setup.jobs.get(&second.id).unwrap().status, ExportStatus::Cancelled);
    assert_eq!(setup.exporter.begins(), 1);
    assert_eq!(CancelAudioExport::new(setup.jobs.clone()).run(&ctx(), first.id).unwrap(), ExportStatus::Done, "finished jobs stay as they are");
}

#[test]
fn an_encoder_failure_fails_the_job() {
    let setup = setup();
    setup.exporter.fail_appends.store(true, Ordering::SeqCst);
    let id = setup.library.add_book();

    let export = start(&setup, &id, ExportFormat::Mp3).unwrap();

    let failed = wait_for_status(&setup, &export.id, ExportStatus::Failed);
    assert_eq!(failed.estimated_seconds_left, None);
    assert!(setup.exporter.events().contains(&Event::Abandoned(0)));
    let file = GetAudioExportFile::new(setup.jobs.clone(), setup.library.reader(), setup.engine.clone()).run(&ctx(), export.id);
    assert_eq!(file.unwrap_err().primary(), ErrorName::ExportNotReady);
}

/// The parts that stay when the voice is gone are hours of work on a phone.
#[test]
fn a_voice_that_is_gone_pauses_the_export_and_keeps_its_parts() {
    let setup = setup_with_settings(GatedEngine::open(), Arc::default(), ONE_SENTENCE_PARTS);
    setup.engine.fail_on(&["Two.", "Code example."], ErrorName::SpeechEngineUnavailable);
    let id = setup.library.add_book();

    let export = start(&setup, &id, ExportFormat::M4b).unwrap();

    let paused = wait_for_the_end_of_a_run(&setup, &export.id);
    assert_eq!((paused.status, paused.paused_by, paused.parts_done), (ExportStatus::Paused, Some(PauseReason::EngineSwitch), 2));
    assert_eq!((paused.error, paused.sentences_left_out), (Some(ErrorName::SpeechEngineUnavailable), 0));
    assert_eq!(setup.store.get(&export.id).unwrap().parts.len(), 2);
    assert!(!setup.exporter.events().contains(&Event::Discard));

    // A voice works again: the shell continues what waited for one.
    setup.engine.fail_on(&[], ErrorName::Internal);
    ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap();
    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!((done.error, done.sentences_left_out), (None, 0));
    assert_eq!(setup.engine.spoken(), SPOKEN, "the finished parts were not made again");
}

fn wait_for_the_end_of_a_run(setup: &Setup, id: &ExportId) -> AudioExport {
    wait_for("the run to end", || setup.jobs.get(id).is_some_and(|export| !export.status.is_active()));
    setup.jobs.get(id).unwrap()
}

#[test]
fn sentences_that_the_voice_cannot_read_are_left_out_and_counted() {
    for (failing, settings) in [(["One.", "Code example."], ONE_SENTENCE_PARTS), (["One.", "Two."], ExportSettings::default())] {
        let setup = setup_with_settings(GatedEngine::open(), Arc::default(), settings);
        setup.engine.fail_on(&failing, ErrorName::SpeechSynthesisFailed);
        let id = setup.library.add_book();

        let export = start(&setup, &id, ExportFormat::M4b).unwrap();

        let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
        assert_eq!((done.sentences_done, done.sentences_total, done.sentences_left_out, done.error), (4, 4, 2, None));
        let read: Vec<&str> = SPOKEN.into_iter().filter(|text| !failing.contains(text)).collect();
        assert_eq!(setup.engine.spoken(), read);
        let appended: Vec<Event> = setup.exporter.events().into_iter().filter(|event| matches!(event, Event::Append(_))).collect();
        assert_eq!(appended, appended_for(&read));
        assert_eq!(setup.exporter.maps()[0].sentences.len(), 2, "the map only has what is in the file");
    }
}

/// Then it isn't the sentences. The listener decides, and what is finished stays.
#[test]
fn three_failures_in_a_row_pause_the_export_until_the_listener_goes_on() {
    let setup = setup_with_settings(GatedEngine::open(), Arc::default(), ONE_SENTENCE_PARTS);
    setup.engine.fail_on(&SPOKEN[1..], ErrorName::SpeechSynthesisFailed);
    let id = setup.library.add_book();

    let export = start(&setup, &id, ExportFormat::M4b).unwrap();

    let paused = wait_for_the_end_of_a_run(&setup, &export.id);
    assert_eq!((paused.status, paused.paused_by, paused.error), (ExportStatus::Paused, Some(PauseReason::User), Some(ErrorName::SpeechSynthesisFailed)));
    assert_eq!((paused.parts_done, paused.sentences_left_out), (3, 2));
    assert!(ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap().is_empty(), "not by itself");

    setup.engine.fail_on(&[], ErrorName::Internal);
    ResumeAudioExport::new(setup.jobs.clone()).run(&ctx(), export.id.clone()).unwrap();
    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!((done.sentences_left_out, setup.engine.spoken()), (2, vec!["Intro".to_string(), "Code example.".to_string()]));
}

/// A file with nothing in it would be no audiobook.
#[test]
fn an_export_of_which_nothing_can_be_read_is_not_done() {
    let setup = setup();
    setup.engine.fail_on(&["One.", "Two."], ErrorName::SpeechSynthesisFailed);
    let id = setup.library.add_book();
    let range = Some(ExportRange { from_sentence: SentenceId(1), to_sentence: SentenceId(2) });

    let export = setup.start.run(&ctx(), StartAudioExportArgs { range, ..args(&id, ExportFormat::M4b) }).unwrap();

    let paused = wait_for_the_end_of_a_run(&setup, &export.id);
    assert_eq!((paused.status, paused.paused_by), (ExportStatus::Paused, Some(PauseReason::User)));
}

/// The sentence that was left out has no mark, and must not make the parts look like another text.
#[test]
fn an_export_with_a_sentence_left_out_goes_on_after_its_book_was_cleaned_again() {
    let setup = setup_with_settings(GatedEngine::new("Two."), Arc::default(), ONE_SENTENCE_PARTS);
    setup.engine.fail_on(&["One."], ErrorName::SpeechSynthesisFailed);
    let id = setup.library.add_book();
    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    setup.engine.wait_until_blocked();
    setup.jobs.pause(&export.id, PauseReason::System).unwrap();
    wait_for("the open part to be abandoned", || setup.exporter.events().contains(&Event::Abandoned(2)));
    setup.engine.release();
    setup.exporter.clear();
    let book = setup.library.store.document(&id).unwrap();
    replace_text(&setup, &cleaned_again(&book, &["Intro", "One.", "Two.", "Three."]));

    ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap();

    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!(setup.exporter.events()[0], Event::BeginPart { index: 2, sample_rate: SAMPLE_RATE }, "nothing is made twice");
    assert_eq!(done.sentences_left_out, 1);
    let map = setup.exporter.maps().pop().unwrap();
    assert_eq!(map.sentences.iter().map(|mark| mark.sentence_id().0).collect::<Vec<_>>(), [0, 2, 3]);
}

/// A record as v0.1 / early v0.2 saved it: no engine id, no pause reason, no location.
fn saved(id: &str, status: ExportStatus) -> ExportRecord {
    ExportRecord {
        export: AudioExport {
            id: ExportId::new(id),
            document_id: id_for(1),
            voice_id: VoiceId::new("af_heart"),
            format: ExportFormat::Mp3,
            speed: ExportSpeed::NORMAL,
            engine_id: String::new(),
            range: None,
            range_label: None,
            title: String::new(),
            status,
            paused_by: None,
            stage: ExportStage::Parts,
            error: None,
            sentences_done: 2,
            sentences_total: 4,
            sentences_left_out: 0,
            parts_done: 0,
            parts_total: 1,
            estimated_seconds_left: Some(9),
            file_bytes: None,
            duration_seconds: None,
            location: None,
            waiting_for_engine: false,
            waiting_for_other_speech: false,
        },
        read_aloud: ReadAloud::default(),
        pauses: PauseStyle::Short,
        corrections: Corrections::default(),
        created_at: at(50),
        file: (status == ExportStatus::Done).then(|| "/exports/old/af_heart.mp3".into()),
        parts: Vec::new(),
        chapters: Vec::new(),
        source_samples: 0,
        sentences: Vec::new(),
        marked_parts: 0,
        text: None,
    }
}

#[test]
fn after_a_restart_interrupted_jobs_are_paused_and_finished_ones_are_still_listed() {
    let store = Arc::new(MemoryRecordStore::default());
    for (id, status) in [("a", ExportStatus::Done), ("b", ExportStatus::Running), ("c", ExportStatus::Queued), ("d", ExportStatus::Cancelled)] {
        store.save(&saved(id, status)).unwrap();
    }

    let setup = setup_with(GatedEngine::open(), store);
    setup.library.add_book();

    let listed = ListAudioExports::new(setup.jobs.clone(), setup.library.reader()).run(&ctx(), id_for(1)).unwrap();
    let statuses: Vec<(&str, ExportStatus)> = listed.iter().map(|export| (export.id.as_str(), export.status)).collect();
    assert_eq!(statuses, [("d", ExportStatus::Cancelled), ("c", ExportStatus::Paused), ("b", ExportStatus::Paused), ("a", ExportStatus::Done)]);
    assert!(listed.iter().all(|export| export.engine_id == ENGINE_ID), "old records get the loaded engine");
    assert!(listed[1..3].iter().all(|export| export.paused_by == Some(PauseReason::System)));
    assert_eq!(listed[3].location, Some(ExportLocation::AppStorage { path: "/exports/old/af_heart.mp3".into() }));
    assert_eq!(setup.store.get(&ExportId::new("b")).unwrap().export.estimated_seconds_left, None);
    assert_eq!(setup.store.get(&ExportId::new("c")).unwrap().export.status, ExportStatus::Paused);
    assert_eq!(setup.exporter.begins(), 0, "interrupted jobs wait for a resume");
}

#[test]
fn starting_the_same_export_twice_returns_the_running_job() {
    let setup = setup_with(GatedEngine::new("Intro"), Arc::default());
    let id = setup.library.add_book();

    let first = start(&setup, &id, ExportFormat::Mp3).unwrap();
    let again = start(&setup, &id, ExportFormat::Mp3).unwrap();

    assert_eq!(again.id, first.id);
    setup.engine.release();
}

#[test]
fn a_newer_export_of_the_same_file_replaces_the_older_finished_one() {
    let setup = setup();
    let id = setup.library.add_book();
    let first = start(&setup, &id, ExportFormat::Mp3).unwrap();
    wait_for_status(&setup, &first.id, ExportStatus::Done);
    setup.library.clock.set(at(200));

    let second = start(&setup, &id, ExportFormat::Mp3).unwrap();
    wait_for_status(&setup, &second.id, ExportStatus::Done);

    let listed = ListAudioExports::new(setup.jobs.clone(), setup.library.reader()).run(&ctx(), id).unwrap();
    assert_eq!(listed.iter().map(|export| export.id.clone()).collect::<Vec<_>>(), [second.id]);
    assert!(setup.store.get(&first.id).is_none());
}

#[test]
fn exports_are_listed_newest_first() {
    let setup = setup_with(GatedEngine::new("Intro"), Arc::default());
    let id = setup.library.add_book();
    let mp3 = start(&setup, &id, ExportFormat::Mp3).unwrap();
    let m4b = start(&setup, &id, ExportFormat::M4b).unwrap();

    let listed = ListAudioExports::new(setup.jobs.clone(), setup.library.reader()).run(&ctx(), id).unwrap();

    assert_eq!(listed.iter().map(|export| export.id.clone()).collect::<Vec<_>>(), [m4b.id, mp3.id]);
    setup.engine.release();
}

#[test]
fn bad_requests_are_refused_before_a_job_is_made() {
    let setup = setup();
    let id = setup.library.add_book();
    let unknown_voice = StartAudioExportArgs { voice_id: VoiceId::new("zz_nobody"), ..args(&id, ExportFormat::Mp3) };

    assert_eq!(setup.start.run(&ctx(), unknown_voice).unwrap_err().primary(), ErrorName::VoiceUnknown);
    assert_eq!(start(&setup, &id_for(9), ExportFormat::Mp3).unwrap_err().primary(), ErrorName::DocumentNotFound);
    setup.exporter.unavailable.store(true, Ordering::SeqCst);
    assert_eq!(start(&setup, &id, ExportFormat::Mp3).unwrap_err().primary(), ErrorName::ExporterUnavailable);

    assert!(setup.jobs.list(&id).is_empty());
    let missing = ExportId::new("nope");
    assert_eq!(GetAudioExport::new(setup.jobs.clone()).run(&ctx(), missing.clone()).unwrap_err().primary(), ErrorName::ExportNotFound);
    assert_eq!(CancelAudioExport::new(setup.jobs.clone()).run(&ctx(), missing).unwrap_err().primary(), ErrorName::ExportNotFound);
    let unknown_document = ListAudioExports::new(setup.jobs.clone(), setup.library.reader()).run(&ctx(), id_for(9));
    assert_eq!(unknown_document.unwrap_err().primary(), ErrorName::DocumentNotFound);
}

fn speech(text: &str) -> SpeechRequest {
    SpeechRequest { text: text.into(), voice_id: VoiceId::new("af_heart") }
}

#[test]
fn playback_goes_before_queued_export_sentences() {
    let setup = setup_with(GatedEngine::new("Intro"), Arc::default());
    let id = setup.library.add_book();
    let export = start(&setup, &id, ExportFormat::Mp3).unwrap();
    setup.engine.wait_until_blocked();

    let listener = setup.worker.submit(SpeechJob { key: key_of(&id, 50), request: speech("Listener."), priority: SpeechPriority::Now });
    setup.engine.release();
    listener.wait().unwrap();
    wait_for_status(&setup, &export.id, ExportStatus::Done);

    assert_eq!(setup.engine.spoken(), ["Intro", "Listener.", "One.", "Two.", "Code example."]);
}

const CHAPTERED_TEXTS: [&str; 6] = ["Alpha", "Aaaa.", "Beta", "Bbbbbb.", "Gamma", "Cc."];

/// Three chapters (a heading and a paragraph each) with a TOC, saved as document 2.
fn chaptered_book(library: &Library) -> DocumentId {
    let id = id_for(2);
    let sentence = |index: usize| Sentence { id: SentenceId(index as u32), text: CHAPTERED_TEXTS[index].into(), page_index: 1, speech_text: None };
    let block = |index: usize, kind| Block {
        id: index as u32,
        kind,
        level: None,
        page_index: 1,
        spoken: true,
        text: None,
        sentences: vec![sentence(index)],
        cue: None,
        image: None,
    };
    let toc = |index: usize| TocEntry {
        id: (index / 2) as u32,
        title: CHAPTERED_TEXTS[index].into(),
        level: 1,
        sentence_id: SentenceId(index as u32),
        page_index: 1,
    };
    let document = Document {
        id: id.clone(),
        title: "Chapter Book".into(),
        source_file_name: "chapters.pdf".into(),
        page_count: 1,
        cleaner_version: 1,
        pages: vec![PageLabel { index: 1, label: "ix".into() }],
        toc: vec![toc(0), toc(2), toc(4)],
        blocks: (0..CHAPTERED_TEXTS.len()).map(|index| block(index, if index % 2 == 0 { BlockKind::Heading } else { BlockKind::Paragraph })).collect(),
    };
    let now = at(100);
    library.store.save(&document, b"%PDF-", &DocumentMeta::added(now)).unwrap();
    id
}

fn start_with(setup: &Setup, args: StartAudioExportArgs) -> AudioExport {
    setup.start.run(&ctx(), args).unwrap()
}

/// The added pauses between the sentences of the chaptered book ([`CHAPTERED_TEXTS`]) in ms: each is a heading or beside one.
const TITLE_PAUSE_MS: usize = 700;

/// A pause goes with the sentence before it, so each chapter begins with its title, and there is none at the end.
#[test]
fn pauses_are_in_the_file_before_the_speed_change_and_the_marks_count_them() {
    for (percent, settings) in [(100, ExportSettings::default()), (100, ONE_SENTENCE_PARTS), (75, ONE_SENTENCE_PARTS), (200, ExportSettings::default())] {
        let setup = setup_with_settings(GatedEngine::open(), Arc::default(), settings);
        let id = chaptered_book(&setup.library);
        let export = StartAudioExportArgs { pauses: PauseStyle::Natural, speed: speed(percent), ..args(&id, ExportFormat::M4b) };
        let export = start_with(&setup, export);
        let done = wait_for_status(&setup, &export.id, ExportStatus::Done);

        let heard_ms = |chars: usize| chars * SAMPLES_PER_CHAR * 1_000 / SAMPLE_RATE as usize;
        let starts: Vec<u64> = (0..CHAPTERED_TEXTS.len())
            .map(|at| ((heard_ms(CHAPTERED_TEXTS[..at].concat().len()) + at * TITLE_PAUSE_MS) * 100 / usize::from(percent)) as u64)
            .collect();
        let map = setup.exporter.maps().pop().unwrap();
        for (mark, expected) in map.sentences.iter().zip(&starts) {
            assert!(mark.start_ms().abs_diff(*expected) <= 3, "{percent} %: {mark:?} should start at {expected}");
        }
        let chapters: Vec<u64> = setup.exporter.chapters()[0].iter().map(|(_, start)| *start).collect();
        assert_eq!(chapters, [0, 2, 4].map(|at| map.sentences[at].start_ms()), "{percent} %");
        let last = CHAPTERED_TEXTS.len() - 1;
        let length = starts[last] + (heard_ms(CHAPTERED_TEXTS[last].len()) * 100 / usize::from(percent)) as u64;
        assert!(map.duration_ms.abs_diff(length) <= 10, "{percent} %: {} should be {length}", map.duration_ms);
        assert_eq!(u64::from(done.duration_seconds.unwrap()), map.duration_ms.div_ceil(1_000));
    }
}

/// So a file never changes in the middle, whatever the listener's setting is by now.
#[test]
fn an_export_keeps_the_pauses_it_was_started_with() {
    let setup = setup_with_settings(GatedEngine::new("Two."), Arc::default(), ONE_SENTENCE_PARTS);
    let id = setup.library.add_book();
    let natural = StartAudioExportArgs { pauses: PauseStyle::Natural, ..args(&id, ExportFormat::M4b) };
    let export = start_with(&setup, natural);
    setup.engine.wait_until_blocked();
    setup.jobs.pause(&export.id, PauseReason::User).unwrap();
    wait_for("the open part to be abandoned", || setup.exporter.events().contains(&Event::Abandoned(2)));
    setup.engine.release();
    setup.exporter.clear();

    let long = StartAudioExportArgs { pauses: PauseStyle::Long, ..args(&id, ExportFormat::M4b) };
    assert_eq!(start_with(&setup, long).id, export.id, "the same file");

    wait_for_status(&setup, &export.id, ExportStatus::Done);
    let samples = |text: &str, pause_ms: usize| Event::Append(text.len() * SAMPLES_PER_CHAR + pause_ms * SAMPLE_RATE as usize / 1_000);
    let appended: Vec<Event> = setup.exporter.events().into_iter().filter(|event| matches!(event, Event::Append(_))).collect();
    assert_eq!(appended, [samples("Two.", 550), samples("Code example.", 0)]);
}

/// A file never changes its words in the middle.
#[test]
fn an_export_keeps_the_corrections_it_was_started_with() {
    let store = Arc::<MemoryRecordStore>::default();
    let setup = setup_with_settings(GatedEngine::new("See Part 2."), store.clone(), ONE_SENTENCE_PARTS);
    let id = numbered_book(&setup.library);
    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    setup.engine.wait_until_blocked();
    setup.jobs.pause(&export.id, PauseReason::User).unwrap();
    wait_for("the open part to be abandoned", || setup.exporter.events().contains(&Event::Abandoned(1)));
    setup.library.corrections.update(&mut |choices| ["rulers", "chapters"].iter().for_each(|id| choices.switch(id, false))).unwrap();
    setup.engine.release();

    assert_eq!(start(&setup, &id, ExportFormat::M4b).unwrap().id, export.id, "the same file");
    wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!(setup.engine.spoken().last().unwrap(), "Henry the Eighth.");
    let map = setup.exporter.maps().pop().unwrap();
    let written: Vec<String> = NUMBERED_TEXTS.iter().map(|text| lectrice_domain::text_hash(text)).collect();
    assert_eq!(map.sentences.iter().map(SentenceMark::hash).collect::<Vec<_>>(), written, "the map knows the text of the book");

    // The next file has the new choice.
    let next = start_with(&setup, StartAudioExportArgs { speed: speed(150), ..args(&id, ExportFormat::M4b) });
    wait_for_status(&setup, &next.id, ExportStatus::Done);
    assert_eq!(setup.engine.spoken().last().unwrap(), "Henry VIII.");
}

const NUMBERED_TEXTS: [&str; 3] = ["Tides.", "See Part II.", "Henry VIII."];

/// Corrections change its second and its third sentence.
fn numbered_book(library: &Library) -> DocumentId {
    let id = chaptered_book(library);
    let mut document = library.store.document(&id).unwrap();
    document.toc.clear();
    document.blocks.truncate(NUMBERED_TEXTS.len());
    for (block, text) in document.blocks.iter_mut().zip(NUMBERED_TEXTS) {
        block.sentences.truncate(1);
        block.sentences[0].text = text.into();
    }
    library.store.save(&document, b"%PDF-", &DocumentMeta::added(at(1))).unwrap();
    id
}

#[test]
fn an_estimate_counts_only_clips_in_the_words_that_are_used_now() {
    let setup = setup();
    let id = numbered_book(&setup.library);
    let clip = CountingEncoder.encode(&lectrice_domain::Audio { samples: vec![0.0; 100], sample_rate: SAMPLE_RATE }).unwrap();
    (0..3).for_each(|sentence| setup.cache.put(&key_of(&id, sentence), &clip).unwrap());
    let cached = || {
        let args = EstimateAudioExportArgs {
            document_id: id.clone(),
            voice_id: VoiceId::new("af_heart"),
            engine_id: None,
            read_aloud: ReadAloud::default(),
            pauses: PauseStyle::Short,
            speed: ExportSpeed::NORMAL,
            range: None,
        };
        let estimate = setup.estimate.run(&ctx(), args).unwrap();
        (estimate.cached_ms_1x, estimate.audio_ms_1x)
    };
    let (some, all) = cached();
    assert!(0 < some && some < all / 2, "only the first sentence: {some} of {all}");
    setup.library.corrections.update(&mut |choices| ["rulers", "chapters"].iter().for_each(|id| choices.switch(id, false))).unwrap();
    assert_eq!(cached(), (all, all));
}

/// 0.5.1 saved no pauses, and its cached clips have none, either.
#[test]
fn an_export_of_an_older_version_ends_as_it_began() {
    let (setup, export) = paused_after_two_parts();
    let store = setup.store.clone();
    drop(setup);
    let mut saved = serde_json::to_value(store.get(&export.id).unwrap()).unwrap();
    saved.as_object_mut().unwrap().remove("pauses").unwrap();
    saved.as_object_mut().unwrap().remove("corrections").unwrap();
    saved["export"].as_object_mut().unwrap().remove("sentencesLeftOut").unwrap();
    store.save(&serde_json::from_value(saved).unwrap()).unwrap();
    let restarted = setup_with_settings(GatedEngine::open(), store, ONE_SENTENCE_PARTS);
    restarted.library.add_book();

    ResumeAudioExports::new(restarted.jobs.clone()).run(&ctx(), ()).unwrap();

    wait_for_status(&restarted, &export.id, ExportStatus::Done);
    let appended: Vec<Event> = restarted.exporter.events().into_iter().filter(|event| matches!(event, Event::Append(_))).collect();
    assert_eq!(appended, appended_for(&SPOKEN[2..]));
}

/// Chapter marks are timed from the 1x audio and divided by the speed; the stretched output is what the parts hold.
#[test]
fn at_two_times_the_chapter_marks_are_halved_and_the_parts_shorter() {
    let setup = setup_with_settings(GatedEngine::open(), Arc::default(), ONE_SENTENCE_PARTS);
    let id = chaptered_book(&setup.library);
    let normal = start(&setup, &id, ExportFormat::M4b).unwrap();
    wait_for_status(&setup, &normal.id, ExportStatus::Done);

    let fast = start_with(&setup, StartAudioExportArgs { speed: speed(200), ..args(&id, ExportFormat::M4b) });
    assert_ne!(fast.id, normal.id, "another speed is another file");
    wait_for_status(&setup, &fast.id, ExportStatus::Done);

    let chapters = setup.exporter.chapters();
    assert_eq!(chapters[0].iter().map(|(title, _)| title.as_str()).collect::<Vec<_>>(), ["Alpha", "Beta", "Gamma"]);
    for (one, two) in chapters[0].iter().zip(&chapters[1]) {
        assert!(two.1.abs_diff(one.1 / 2) <= 10, "{one:?} vs {two:?}");
    }
    assert!(chapters[0][1].1 > 0);
    assert_eq!(setup.stretch.speeds(), [200; 6], "one stretcher per part");
    let target = setup.exporter.assembled().pop().unwrap();
    assert_eq!((target.file_stem.as_str(), target.speed), ("af_heart.fake-engine.200", speed(200)));
    let half_alpha = "Alpha".len() * SAMPLES_PER_CHAR / 2;
    assert!(setup.exporter.events().contains(&Event::Append(half_alpha)));
}

/// Marks follow what the earlier parts really hold, so a stretcher's error per part never adds up over a book.
#[test]
fn chapter_marks_follow_the_real_length_of_the_earlier_parts() {
    let setup = setup_with_settings(GatedEngine::open(), Arc::default(), ONE_SENTENCE_PARTS);
    setup.stretch.flush_tail.store(SAMPLE_RATE as usize / 10, Ordering::SeqCst);
    let id = chaptered_book(&setup.library);

    let fast = start_with(&setup, StartAudioExportArgs { speed: speed(200), ..args(&id, ExportFormat::M4b) });
    wait_for_status(&setup, &fast.id, ExportStatus::Done);

    let mut part_starts_ms = Vec::new();
    let mut written = 0;
    for event in setup.exporter.events() {
        match event {
            Event::BeginPart { .. } => part_starts_ms.push((written as f64 * 1000.0 / f64::from(SAMPLE_RATE)).round() as u64),
            Event::Append(samples) => written += samples,
            _ => {}
        }
    }
    let marks: Vec<u64> = setup.exporter.chapters()[0].iter().map(|(_, start_ms)| *start_ms).collect();
    assert_eq!(marks.len(), 3);
    for mark in &marks {
        assert!(part_starts_ms.contains(mark), "{mark} ms is not a part start {part_starts_ms:?}");
    }
    assert!(marks[2] >= 400, "four 100 ms tails come before the third chapter");
}

/// A newer export of the same target doesn't drop one the user moved to shared storage: that is another file.
#[test]
fn an_export_moved_to_shared_storage_is_not_replaced() {
    let setup = setup();
    let id = setup.library.add_book();
    let first = start(&setup, &id, ExportFormat::M4b).unwrap();
    wait_for_status(&setup, &first.id, ExportStatus::Done);
    setup.jobs.mark_saved(&first.id, "content://media/3".into()).unwrap();
    setup.library.clock.set(at(200));

    let second = start(&setup, &id, ExportFormat::M4b).unwrap();
    wait_for_status(&setup, &second.id, ExportStatus::Done);

    assert_eq!(setup.jobs.list(&id).len(), 2);
    assert!(setup.store.get(&first.id).is_some());
}

/// A resumed export takes its speed from the record.
#[test]
fn a_resumed_export_keeps_its_speed() {
    let setup = setup_with_settings(GatedEngine::new("Beta"), Arc::default(), ONE_SENTENCE_PARTS);
    let id = chaptered_book(&setup.library);
    let export = start_with(&setup, StartAudioExportArgs { speed: speed(150), ..args(&id, ExportFormat::M4b) });
    setup.engine.wait_until_blocked();
    let pause = PauseAudioExportArgs { id: export.id.clone(), reason: PauseReason::User };
    PauseAudioExport::new(setup.jobs.clone()).run(&ctx(), pause).unwrap();
    wait_for("the open part to be abandoned", || setup.exporter.events().contains(&Event::Abandoned(2)));
    setup.engine.release();

    let same = start_with(&setup, StartAudioExportArgs { speed: speed(150), ..args(&id, ExportFormat::M4b) });
    assert_eq!(same.id, export.id, "the same file continues the paused job");
    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);

    assert_eq!(done.speed, speed(150));
    assert!(setup.stretch.speeds().iter().all(|percent| *percent == 150));
    let begins: Vec<u32> =
        setup.exporter.events().iter().filter_map(|event| if let Event::BeginPart { index, .. } = event { Some(*index) } else { None }).collect();
    assert_eq!(begins, [0, 1, 2, 2, 3, 4, 5], "part 2 is made again, the finished ones are not");
}

/// Another speed while one is paused is a new job.
#[test]
fn another_speed_of_a_paused_export_is_a_new_job() {
    let setup = setup_with_settings(GatedEngine::new("Beta"), Arc::default(), ONE_SENTENCE_PARTS);
    let id = chaptered_book(&setup.library);
    let first = start_with(&setup, StartAudioExportArgs { speed: speed(150), ..args(&id, ExportFormat::M4b) });
    setup.engine.wait_until_blocked();
    setup.jobs.pause(&first.id, PauseReason::User).unwrap();

    let other = start_with(&setup, StartAudioExportArgs { speed: speed(125), ..args(&id, ExportFormat::M4b) });

    assert_ne!(other.id, first.id);
    assert_eq!(setup.jobs.get(&first.id).unwrap().status, ExportStatus::Paused);
    setup.engine.release();
}

#[test]
fn a_baked_in_speed_needs_a_time_stretch() {
    let setup = setup();
    let id = setup.library.add_book();
    let deps = StartAudioExportDeps {
        jobs: setup.jobs.clone(),
        engine: setup.engine.clone(),
        reader: setup.library.reader(),
        exporter: setup.exporter.clone(),
        time_stretch: None,
        corrections: setup.library.corrections.clone(),
    };
    let start = StartAudioExport::new(deps, ExportSettings::default());

    let error = start.run(&ctx(), StartAudioExportArgs { speed: speed(150), ..args(&id, ExportFormat::M4b) }).unwrap_err();

    assert_eq!(error.primary(), ErrorName::RequestInvalid);
    assert!(start.run(&ctx(), args(&id, ExportFormat::M4b)).is_ok());
}

#[test]
fn short_file_names_keep_the_1_0_name_for_whole_book_1x_exports() {
    let settings = ExportSettings { short_file_names: true, ..ExportSettings::default() };
    let setup = setup_with_settings(GatedEngine::open(), Arc::default(), settings);
    let id = setup.library.add_book();

    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    wait_for_status(&setup, &export.id, ExportStatus::Done);

    assert_eq!(setup.exporter.assembled()[0].file_stem, "af_heart");
}

/// An export for another engine waits in the queue; the loaded engine's exports run.
#[test]
fn an_export_for_another_engine_waits() {
    let setup = setup();
    let id = setup.library.add_book();

    let other = start_with(&setup, StartAudioExportArgs { engine_id: Some("other-engine".into()), ..args(&id, ExportFormat::M4b) });
    let loaded = start(&setup, &id, ExportFormat::M4b).unwrap();

    assert!(other.waiting_for_engine && !loaded.waiting_for_engine);
    wait_for_status(&setup, &loaded.id, ExportStatus::Done);
    let waiting = setup.jobs.get(&other.id).unwrap();
    assert_eq!((waiting.status, waiting.waiting_for_engine, waiting.engine_id.as_str()), (ExportStatus::Queued, true, "other-engine"));
    assert_eq!(setup.exporter.begins(), 1);
    assert!(!setup.store.get(&other.id).unwrap().export.waiting_for_engine, "never stored");
}

/// The Windows test of 2026-12-24: two books were opened and left, then the third one was exported. Its export waited until the read-ahead of the
/// others was made, and then behind them again, because its own read-ahead had asked for the same sentences.
#[test]
fn an_export_does_not_wait_for_the_books_that_were_opened_before() {
    let setup = setup_with(GatedEngine::new("Left 1."), Arc::default());
    let id = setup.library.add_book();
    let book = setup.library.store.document(&id).unwrap();
    let left = Document { id: id_for(2), ..cleaned_again(&book, &["Left 0.", "Left 1.", "Left 2.", "Left 3."]) };
    let settings = ReadAheadSettings { read_ahead_minutes: 1, keep_minutes_per_document: 60 };
    let deps = ReadAheadDeps {
        worker: setup.worker.clone(),
        reader: setup.library.reader(),
        cache: setup.cache.clone(),
        retention: setup.cache.clone(),
        encoder: Arc::new(CountingEncoder),
    };
    let read_ahead = ReadAhead::new(deps, settings).unwrap();
    let open = |document: &Document| {
        let key = AudioKey { document_id: document.id.clone(), cleaner_version: document.cleaner_version, ..key_of(&id, 0) };
        read_ahead.follow(ListenerPosition { document, key: &key, rate: 1.0, read_aloud: ReadAloud::default(), corrections: &Corrections::default() })
    };
    open(&left);
    setup.engine.wait_until_blocked();
    open(&book);

    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    wait_for("the export to ask for its sentences", || setup.worker.queued_at(SpeechPriority::Export) == SPOKEN.len());
    setup.worker.listener_paused();
    setup.engine.release();
    wait_for_status(&setup, &export.id, ExportStatus::Done);

    assert_eq!(setup.engine.spoken()[1..], SPOKEN, "only the sentence that was being made comes before the export");
}

/// While other speech goes first, an export says so, and the wait is no part of the time left.
#[test]
fn an_export_says_that_it_waits_and_does_not_count_the_wait() {
    const WAIT: Duration = Duration::from_millis(1_500);
    let setup = setup_with(GatedEngine::new("for a phone"), Arc::default());
    let id = setup.library.add_book();
    let other = setup.worker.submit(SpeechJob { key: key_of(&id, 99), request: speech("for a phone"), priority: SpeechPriority::Now });
    setup.engine.wait_until_blocked();
    let asked = Instant::now();

    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    assert!(!export.waiting_for_other_speech);
    wait_for("the export to say that it waits", || setup.jobs.get(&export.id).unwrap().waiting_for_other_speech);
    let waiting = setup.jobs.get(&export.id).unwrap();
    assert_eq!((waiting.status, waiting.estimated_seconds_left), (ExportStatus::Running, None));
    std::thread::sleep(WAIT.saturating_sub(asked.elapsed()));
    setup.engine.release();
    other.wait().unwrap();

    assert!(!wait_for_status(&setup, &export.id, ExportStatus::Done).waiting_for_other_speech);
    let first = setup.store.seconds_left()[0];
    assert!(first <= 1, "the first sentence of 5 letters took no time, so the 21 letters after it need none: {first} s");
}

/// An export that is paused, or was waiting when the app stopped, doesn't wait for its turn any more.
#[test]
fn a_paused_export_does_not_wait_for_other_speech() {
    let setup = setup_with(GatedEngine::new("for a phone"), Arc::default());
    let id = setup.library.add_book();
    let other = setup.worker.submit(SpeechJob { key: key_of(&id, 99), request: speech("for a phone"), priority: SpeechPriority::Now });
    setup.engine.wait_until_blocked();
    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    wait_for("the export to say that it waits", || setup.jobs.get(&export.id).unwrap().waiting_for_other_speech);

    let paused = setup.jobs.pause(&export.id, PauseReason::User).unwrap();
    assert!(!paused.waiting_for_other_speech);

    let resumed = setup.jobs.resume(&export.id).unwrap();
    assert!(!resumed.waiting_for_other_speech);
    setup.engine.release();
    other.wait().unwrap();
    assert!(!wait_for_status(&setup, &export.id, ExportStatus::Done).waiting_for_other_speech);
}

/// Too little room is said before any work, with the numbers; a paused export still continues (it keeps its parts).
#[test]
fn an_export_that_does_not_fit_is_refused_before_it_starts() {
    let setup = setup_with(GatedEngine::new("Intro"), Arc::default());
    let id = setup.library.add_book();
    let needed_bytes = (SPOKEN.concat().len() as f64 / PauseStyle::Short.chars_per_second() * 1000.0).round() as u64;
    *setup.exporter.free_bytes.lock().unwrap() = Some(needed_bytes - 1);

    let refused = start(&setup, &id, ExportFormat::M4b).unwrap_err();

    assert_eq!(refused.primary(), ErrorName::StorageFull);
    assert_eq!(refused.disk_space(), Some(DiskSpace { needed_bytes, free_bytes: needed_bytes - 1 }));
    assert!(setup.jobs.list_all().is_empty() && setup.exporter.events().is_empty(), "nothing was started");

    *setup.exporter.free_bytes.lock().unwrap() = Some(needed_bytes);
    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    setup.engine.wait_until_blocked();
    setup.jobs.pause(&export.id, PauseReason::User).unwrap();
    *setup.exporter.free_bytes.lock().unwrap() = Some(0);
    assert_eq!(start(&setup, &id, ExportFormat::M4b).unwrap().id, export.id, "continues");
    setup.engine.release();
}

/// Out of space while writing a part pauses the export and keeps the finished parts; only the user resumes it.
#[test]
fn out_of_space_while_writing_pauses_and_keeps_the_finished_parts() {
    let setup = setup_with_settings(GatedEngine::open(), Arc::default(), ONE_SENTENCE_PARTS);
    *setup.exporter.full_from_part.lock().unwrap() = Some(2);
    let id = setup.library.add_book();

    let export = start(&setup, &id, ExportFormat::M4b).unwrap();

    let paused = wait_for_status(&setup, &export.id, ExportStatus::Paused);
    assert_eq!(
        (paused.paused_by, paused.error, paused.stage, paused.parts_done),
        (Some(PauseReason::StorageFull), Some(ErrorName::StorageFull), ExportStage::Parts, 2)
    );
    assert_eq!(setup.store.get(&export.id).unwrap().parts.iter().map(|part| part.index).collect::<Vec<_>>(), [0, 1]);
    assert!(!setup.exporter.events().contains(&Event::Discard));
    assert!(ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap().is_empty(), "a full disk waits for room");

    *setup.exporter.full_from_part.lock().unwrap() = None;
    setup.exporter.clear();
    let resumed = ResumeAudioExport::new(setup.jobs.clone()).run(&ctx(), export.id.clone()).unwrap();
    assert_eq!((resumed.status, resumed.paused_by, resumed.error), (ExportStatus::Queued, None, None));
    wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!(setup.exporter.events()[0], Event::BeginPart { index: 2, sample_rate: SAMPLE_RATE });
}

/// Out of space while joining the parts pauses at the assemble stage; resuming only joins them.
#[test]
fn out_of_space_while_assembling_pauses_and_resuming_only_assembles() {
    let setup = setup_with_settings(GatedEngine::open(), Arc::default(), ONE_SENTENCE_PARTS);
    setup.exporter.full_when_assembling.store(true, Ordering::SeqCst);
    let id = setup.library.add_book();

    let export = start(&setup, &id, ExportFormat::M4b).unwrap();

    let paused = wait_for_status(&setup, &export.id, ExportStatus::Paused);
    assert_eq!((paused.paused_by, paused.stage, paused.parts_done), (Some(PauseReason::StorageFull), ExportStage::Assemble, 4));
    assert!(!setup.exporter.events().contains(&Event::Discard));

    setup.exporter.full_when_assembling.store(false, Ordering::SeqCst);
    setup.exporter.clear();
    setup.jobs.resume(&export.id).unwrap();
    wait_for_status(&setup, &export.id, ExportStatus::Done);
    let events = setup.exporter.events();
    assert_eq!(setup.exporter.begins(), 0, "{events:?}");
    assert!(matches!(&events[0], Event::Assemble { parts, .. } if parts == &[0, 1, 2, 3]));
}

/// User pauses wait for the user; system pauses continue with "resume what you can".
#[test]
fn only_system_and_engine_switch_pauses_resume_by_themselves() {
    let setup = setup_with(GatedEngine::new("Intro"), Arc::default());
    let id = setup.library.add_book();
    let by_user = start(&setup, &id, ExportFormat::Mp3).unwrap();
    let by_system = start(&setup, &id, ExportFormat::M4b).unwrap();
    setup.engine.wait_until_blocked();

    setup.jobs.pause(&by_user.id, PauseReason::User).unwrap();
    let paused = PauseAudioExports::new(setup.jobs.clone()).run(&ctx(), PauseReason::System).unwrap();
    assert_eq!(paused.iter().map(|export| export.id.as_str()).collect::<Vec<_>>(), [by_system.id.as_str()]);

    let active = ResumeAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap();

    assert_eq!(active.iter().map(|export| export.id.as_str()).collect::<Vec<_>>(), [by_system.id.as_str()]);
    assert_eq!(setup.jobs.get(&by_user.id).unwrap().paused_by, Some(PauseReason::User));
    setup.engine.release();
}

/// A range export reads only its sentences, opens with its chapter and names the file and title after it.
#[test]
fn a_range_export_covers_only_its_sentences() {
    let setup = setup();
    let id = chaptered_book(&setup.library);
    let range = ExportRange { from_sentence: SentenceId(3), to_sentence: SentenceId(4) };

    let export = start_with(&setup, StartAudioExportArgs { range: Some(range), range_label: Some("Ch. 2–3".into()), ..args(&id, ExportFormat::M4b) });
    assert_eq!((export.sentences_total, export.range), (2, Some(range)));
    wait_for_status(&setup, &export.id, ExportStatus::Done);

    assert_eq!(setup.engine.spoken(), ["Bbbbbb.", "Gamma"]);
    let target = setup.exporter.assembled().pop().unwrap();
    assert_eq!((target.title.as_str(), target.file_stem.as_str()), ("Chapter Book (Ch. 2–3)", "af_heart.fake-engine.100.s3-4"));
    let gamma_ms = ("Bbbbbb.".len() * SAMPLES_PER_CHAR) as u64 * 1000 / u64::from(SAMPLE_RATE);
    assert_eq!(setup.exporter.chapters()[0], [("Beta".to_string(), 0), ("Gamma".to_string(), gamma_ms)]);

    let whole = start(&setup, &id, ExportFormat::M4b).unwrap();
    assert_ne!(whole.id, export.id, "the whole book is another file");
    for bad in
        [ExportRange { from_sentence: SentenceId(4), to_sentence: SentenceId(3) }, ExportRange { from_sentence: SentenceId(0), to_sentence: SentenceId(6) }]
    {
        let refused = setup.start.run(&ctx(), StartAudioExportArgs { range: Some(bad), ..args(&id, ExportFormat::M4b) });
        assert_eq!(refused.unwrap_err().primary(), ErrorName::RequestInvalid);
    }
}

/// Sizes from the text, the cached part, and cumulative offsets per TOC entry and per part.
#[test]
fn an_estimate_sizes_the_export_without_making_audio() {
    let setup = setup_with_settings(GatedEngine::open(), Arc::default(), ONE_SENTENCE_PARTS);
    let id = chaptered_book(&setup.library);
    let clip = CountingEncoder.encode(&lectrice_domain::Audio { samples: vec![0.0; 10], sample_rate: SAMPLE_RATE }).unwrap();
    setup.cache.put(&AudioKey { document_id: id.clone(), ..key_of(&id, 1) }, &clip).unwrap();
    let ms = |texts: &[&str]| (texts.concat().len() as f64 / PauseStyle::Short.chars_per_second() * 1000.0).round() as u64;
    let estimate_args = EstimateAudioExportArgs {
        document_id: id.clone(),
        voice_id: VoiceId::new("af_heart"),
        engine_id: None,
        read_aloud: ReadAloud::default(),
        pauses: PauseStyle::Short,
        speed: speed(200),
        range: Some(ExportRange { from_sentence: SentenceId(0), to_sentence: SentenceId(3) }),
    };

    let estimate = setup.estimate.run(&ctx(), estimate_args.clone()).unwrap();

    assert_eq!((estimate.sentences, estimate.parts), (4, 4));
    assert_eq!(estimate.audio_ms_1x, ms(&CHAPTERED_TEXTS[..4]));
    assert_eq!(estimate.output_ms, (estimate.audio_ms_1x as f64 / 2.0).round() as u64);
    assert!(estimate.cached_ms_1x.abs_diff(ms(&["Aaaa."])) <= 1, "{}", estimate.cached_ms_1x);
    assert_eq!(estimate.total_audio_ms_1x, ms(&CHAPTERED_TEXTS));
    let toc: Vec<(u32, u32, u64)> = estimate.toc_offsets.iter().map(|offset| (offset.toc_index, offset.first_sentence.0, offset.audio_ms_1x_before)).collect();
    assert_eq!(toc, [(0, 0, 0), (1, 2, ms(&CHAPTERED_TEXTS[..2])), (2, 4, ms(&CHAPTERED_TEXTS[..4]))]);
    assert_eq!(estimate.part_offsets.len(), 6);
    assert_eq!((estimate.part_offsets[3].first_sentence, estimate.part_offsets[3].page_label.as_str()), (SentenceId(3), "ix"));
    assert_eq!(estimate.part_offsets[3].audio_ms_1x_before, ms(&CHAPTERED_TEXTS[..3]));
    assert_eq!(setup.cache.refreshes(), 1, "the cache index is re-read first");
    assert!(setup.engine.spoken().is_empty());

    // The pauses count in every length, and cost the voice nothing.
    let natural = setup.estimate.run(&ctx(), EstimateAudioExportArgs { pauses: PauseStyle::Natural, ..estimate_args }).unwrap();
    let ms = |texts: &[&str], pauses: usize| {
        (texts.concat().len() as f64 / PauseStyle::Natural.chars_per_second() * 1000.0).round() as u64 + (pauses * TITLE_PAUSE_MS) as u64
    };
    assert_eq!((natural.audio_ms_1x, natural.total_audio_ms_1x), (ms(&CHAPTERED_TEXTS[..4], 3), ms(&CHAPTERED_TEXTS, 5)));
    assert_eq!(natural.toc_offsets[2].audio_ms_1x_before, ms(&CHAPTERED_TEXTS[..4], 4));
    assert_eq!(natural.part_offsets[3].audio_ms_1x_before, ms(&CHAPTERED_TEXTS[..3], 3));
    let to_make = ms(&["Alpha", "Beta", "Bbbbbb."], 0);
    assert_eq!(natural.audio_ms_1x - natural.cached_ms_1x, to_make);
}

/// Finished exports can be deleted (file and record); unfinished ones must be cancelled first.
#[test]
fn a_finished_export_is_deleted_with_its_file_and_an_unfinished_one_is_refused() {
    let setup = setup_with(GatedEngine::new("Intro"), Arc::default());
    let id = setup.library.add_book();
    let running = start(&setup, &id, ExportFormat::Mp3).unwrap();
    setup.engine.wait_until_blocked();

    assert_eq!(DeleteAudioExport::new(setup.jobs.clone()).run(&ctx(), running.id.clone()).unwrap_err().primary(), ErrorName::RequestInvalid);
    setup.engine.release();
    wait_for_status(&setup, &running.id, ExportStatus::Done);

    DeleteAudioExport::new(setup.jobs.clone()).run(&ctx(), running.id.clone()).unwrap();

    assert_eq!(setup.exporter.deleted().len(), 1);
    assert!(setup.jobs.get(&running.id).is_none() && setup.store.get(&running.id).is_none());
}

/// A file moved to shared storage is only a handle afterwards; deleting the record leaves it to the shell.
#[test]
fn a_saved_export_keeps_only_its_shared_handle() {
    let setup = setup();
    let id = setup.library.add_book();
    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    wait_for_status(&setup, &export.id, ExportStatus::Done);
    let mark = MarkExportSaved::new(setup.jobs.clone());

    let saved = mark.run(&ctx(), MarkExportSavedArgs { id: export.id.clone(), uri: "content://media/7".into() }).unwrap();

    assert_eq!(saved.location, Some(ExportLocation::Shared { uri: "content://media/7".into() }));
    assert!(setup.store.get(&export.id).unwrap().file.is_none());
    let file = GetAudioExportFile::new(setup.jobs.clone(), setup.library.reader(), setup.engine.clone()).run(&ctx(), export.id.clone());
    assert_eq!(file.unwrap_err().primary(), ErrorName::ExportNotFound);
    DeleteAudioExport::new(setup.jobs.clone()).run(&ctx(), export.id).unwrap();
    assert!(setup.exporter.deleted().is_empty());
    let blank = mark.run(&ctx(), MarkExportSavedArgs { id: ExportId::new("x"), uri: " ".into() });
    assert_eq!(blank.unwrap_err().primary(), ErrorName::RequestInvalid);
}

#[test]
fn every_export_is_listed_across_documents() {
    let setup = setup();
    let first = setup.library.add_book();
    let second = chaptered_book(&setup.library);
    let a = start(&setup, &first, ExportFormat::Mp3).unwrap();
    wait_for_status(&setup, &a.id, ExportStatus::Done);
    let b = start(&setup, &second, ExportFormat::M4b).unwrap();
    wait_for_status(&setup, &b.id, ExportStatus::Done);

    let all = ListAllAudioExports::new(setup.jobs.clone()).run(&ctx(), ()).unwrap();

    assert_eq!(all.iter().map(|export| export.id.clone()).collect::<Vec<_>>(), [b.id, a.id]);
}

/// Purging a document cancels its unfinished exports and keeps the finished ones unless asked.
#[test]
fn purging_a_document_cancels_its_unfinished_exports_and_keeps_finished_ones() {
    let store = Arc::new(MemoryRecordStore::default());
    store.save(&saved("old-done", ExportStatus::Done)).unwrap();
    store.save(&saved("old-failed", ExportStatus::Failed)).unwrap();
    let setup = setup_with(GatedEngine::new("Intro"), store);
    let id = setup.library.add_book();
    let running = start(&setup, &id, ExportFormat::Mp3).unwrap();
    setup.engine.wait_until_blocked();
    let queued = start(&setup, &id, ExportFormat::M4b).unwrap();

    let purged = setup.jobs.purge_document(&id, false).unwrap();

    assert_eq!((purged.cancelled, purged.deleted, purged.kept), (2, 0, 2));
    assert!(setup.jobs.get(&queued.id).is_none() && setup.store.get(&queued.id).is_none());
    assert_eq!(setup.store.get(&running.id).unwrap().export.status, ExportStatus::Cancelled, "a crash now can't resume it");
    setup.engine.release();
    wait_for("the running export to be dropped", || setup.jobs.get(&running.id).is_none());
    assert!(setup.store.get(&running.id).is_none());
    assert!(setup.exporter.events().contains(&Event::Discard), "its parts are deleted");
    assert_eq!(setup.jobs.purge_document(&id, true).unwrap().deleted, 2);
    assert_eq!(setup.exporter.deleted(), [std::path::PathBuf::from("/exports/old/af_heart.mp3")]);
    assert!(setup.jobs.list_all().is_empty());
}

/// Parts say nothing about the book's name, so every export that isn't put together yet gets the new one.
#[test]
fn a_renamed_book_names_the_export_that_is_still_running() {
    let setup = setup_with(GatedEngine::new("Two."), Arc::default());
    let id = setup.library.add_book();
    let export = start(&setup, &id, ExportFormat::M4b).unwrap();
    setup.engine.wait_until_blocked();

    setup.library.store.set_custom_title(&id, Some("Shore Birds")).unwrap();
    assert_eq!(setup.jobs.rename_document(&id).unwrap(), 1);
    assert_eq!(setup.jobs.rename_document(&id_for(9)).unwrap_err().primary(), ErrorName::DocumentNotFound);

    assert_eq!(setup.store.get(&export.id).unwrap().export.title, "Shore Birds", "saved at once");
    setup.engine.release();
    let done = wait_for_status(&setup, &export.id, ExportStatus::Done);
    assert_eq!((done.title.as_str(), setup.exporter.assembled()[0].title.as_str()), ("Shore Birds", "Shore Birds"));
}

#[test]
fn a_paused_part_of_a_renamed_book_keeps_its_label_and_a_finished_file_its_name() {
    let setup = setup_with(GatedEngine::new("Gamma"), Arc::default());
    let id = chaptered_book(&setup.library);
    let range = |from, to| Some(ExportRange { from_sentence: SentenceId(from), to_sentence: SentenceId(to) });
    let first = start_with(&setup, StartAudioExportArgs { range: range(0, 1), range_label: Some("Ch. 1".into()), ..args(&id, ExportFormat::M4b) });
    wait_for_status(&setup, &first.id, ExportStatus::Done);
    let second = start_with(&setup, StartAudioExportArgs { range: range(3, 4), range_label: Some("Ch. 2–3".into()), ..args(&id, ExportFormat::M4b) });
    setup.engine.wait_until_blocked();
    setup.jobs.pause(&second.id, PauseReason::User).unwrap();

    setup.library.store.set_custom_title(&id, Some("Shore Birds")).unwrap();
    assert_eq!(setup.jobs.rename_document(&id).unwrap(), 1);
    setup.engine.release();
    setup.jobs.resume(&second.id).unwrap();
    wait_for_status(&setup, &second.id, ExportStatus::Done);

    let titles: Vec<String> = setup.exporter.assembled().into_iter().map(|target| target.title).collect();
    assert_eq!(titles, ["Chapter Book (Ch. 1)", "Shore Birds (Ch. 2–3)"]);
    let file_of = |id: &ExportId| {
        let service = GetAudioExportFile::new(setup.jobs.clone(), setup.library.reader(), setup.engine.clone());
        service.run(&ctx(), id.clone()).unwrap().title
    };
    assert_eq!((file_of(&first.id), file_of(&second.id)), ("Chapter Book".into(), "Shore Birds".into()));
    let new = start(&setup, &id, ExportFormat::Mp3).unwrap();
    assert_eq!(new.title, "Shore Birds", "a new export starts with the new name");
}

/// Whatever comes first, starting an export or renaming its book: no unfinished export is left with the old name.
#[test]
fn renaming_while_exports_start_leaves_no_old_name() {
    let setup = setup_with(GatedEngine::new("Intro"), Arc::default());
    let id = setup.library.add_book();
    for round in 0..50 {
        let name = format!("Name {round}");
        let started = std::thread::scope(|scope| {
            let starting = scope.spawn(|| {
                let speed = speed([75, 80, 85, 90, 95][round % 5]);
                start_with(&setup, StartAudioExportArgs { speed, ..args(&id, ExportFormat::Mp3) })
            });
            setup.library.store.set_custom_title(&id, Some(&name)).unwrap();
            setup.jobs.rename_document(&id).unwrap();
            starting.join().unwrap()
        });
        assert_eq!(setup.jobs.get(&started.id).unwrap().title, name);
        if started.id != setup.jobs.list_all().last().unwrap().id {
            setup.jobs.cancel(&started.id).unwrap();
        }
    }
    setup.jobs.pause_all(PauseReason::User).unwrap();
    setup.engine.release();
}
