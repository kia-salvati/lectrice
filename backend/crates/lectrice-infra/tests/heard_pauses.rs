//! The quiet between two sentences as somebody hears it, in a finished audiobook and clip by clip, with the real voice and the real ffmpeg:
//! `cargo test -p lectrice-infra --test heard_pauses -- --ignored --nocapture`.

#[expect(dead_code, reason = "the third text is for the measuring in speech_pauses.rs")]
mod invented_books;

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use invented_books::{MANUAL, STORY, document};
use lectrice_app::exports::{ExportDeps, ExportJobs, ExportSettings, ExportSpeech, StartAudioExport, StartAudioExportArgs, StartAudioExportDeps};
use lectrice_app::speech::{HelperWait, ReadAhead, ReadAheadDeps, ReadAheadSettings, SpeakSentence, SpeakSentenceArgs, SpeakSentenceDeps, SpeechWorker};
use lectrice_app::{RequestContext, UseCase};
use lectrice_domain::{
    Audio, AudioCache, AudioDecoder, AudioEncoder, AudioKey, Document, DocumentMeta, DocumentWriter, ExportFormat, ExportSpeed, ExportStatus, PauseStyle,
    ReadAloud, SentenceId, SpeechEngine, Timestamp, VoiceId, pause_after,
};
use lectrice_infra::export::mp4_map::read_audiobook;
use lectrice_infra::{
    FfmpegExporter, FsAudioCache, FsCorrectionStore, FsDocumentRepository, FsExportRecordStore, KokoroSettings, KokoroSpeechEngine, KokoroVariant,
    SonicTimeStretch, SystemClock, WavDecoder, WavEncoder,
};
use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};
use tempfile::TempDir;

const VOICE: &str = "af_heart";
/// Its speaker number in the bundle.
const SPEAKER: i32 = 3;
const RATE: u32 = 24_000;
const QUIET: f32 = 0.01;
/// How far from the table a pause may be.
const TOLERANCE_MS: f64 = 100.0;
const EXPORT_LIMIT: Duration = Duration::from_secs(600);

struct Listener {
    dir: TempDir,
    engine: Arc<dyn SpeechEngine>,
    library: Arc<FsDocumentRepository>,
    cache: Arc<FsAudioCache>,
    worker: Arc<SpeechWorker>,
    speak: SpeakSentence,
}

fn model_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../models/kokoro-multi-lang-v1_0")
}

fn listener(books: &[&Document]) -> Listener {
    let settings = KokoroSettings { model_dir: model_dir(), variant: KokoroVariant::Fp32, num_threads: 4, provider: "cpu".into() };
    let engine: Arc<dyn SpeechEngine> = Arc::new(KokoroSpeechEngine::load(&settings).unwrap());
    let dir = TempDir::new().unwrap();
    let library = Arc::new(FsDocumentRepository::new(dir.path()));
    for book in books {
        library.save(book, b"%PDF-", &DocumentMeta::added(Timestamp::UNIX_EPOCH)).unwrap();
    }
    let cache = Arc::new(FsAudioCache::open(dir.path(), 1 << 30).unwrap());
    let worker = Arc::new(SpeechWorker::start(engine.clone()).unwrap());
    let read_ahead =
        ReadAheadDeps { worker: worker.clone(), reader: library.clone(), cache: cache.clone(), retention: cache.clone(), encoder: Arc::new(WavEncoder) };
    let settings = ReadAheadSettings { read_ahead_minutes: 0, keep_minutes_per_document: 60 };
    let speak = SpeakSentence::new(SpeakSentenceDeps {
        engine: engine.clone(),
        worker: worker.clone(),
        reader: library.clone(),
        cache: cache.clone(),
        encoder: Arc::new(WavEncoder),
        decoder: Arc::new(WavDecoder),
        corrections: Arc::new(FsCorrectionStore::new(dir.path())),
        read_ahead: Arc::new(ReadAhead::new(read_ahead, settings).unwrap()),
        helper: None,
        helper_wait: HelperWait::default(),
    });
    Listener { dir, engine, library, cache, worker, speak }
}

fn is_quiet(sample: &f32) -> bool {
    sample.abs() <= QUIET
}

fn ms(samples: usize) -> f64 {
    samples as f64 * 1_000.0 / f64::from(RATE)
}

impl Listener {
    /// The finished file as it sounds, and where it says that its sentences begin.
    fn export(&self, book: &Document, pauses: PauseStyle, speed: ExportSpeed) -> (Vec<f32>, Vec<(SentenceId, u64)>) {
        let exporter = Arc::new(FfmpegExporter::new("ffmpeg", self.dir.path()));
        let deps = ExportDeps {
            speech: Some(ExportSpeech { worker: self.worker.clone(), engine: self.engine.clone() }),
            reader: self.library.clone(),
            cache: self.cache.clone(),
            decoder: Arc::new(WavDecoder),
            exporter: exporter.clone(),
            store: Arc::new(FsExportRecordStore::new(self.dir.path())),
            clock: Arc::new(SystemClock),
            time_stretch: Some(Arc::new(SonicTimeStretch)),
        };
        let jobs = Arc::new(ExportJobs::start(deps, ExportSettings::default()).unwrap());
        let start_deps = StartAudioExportDeps {
            jobs: jobs.clone(),
            engine: self.engine.clone(),
            reader: self.library.clone(),
            exporter,
            time_stretch: Some(Arc::new(SonicTimeStretch)),
            corrections: Arc::new(FsCorrectionStore::new(self.dir.path())),
        };
        let args = StartAudioExportArgs {
            document_id: book.id.clone(),
            voice_id: VoiceId::new(VOICE),
            format: ExportFormat::M4b,
            read_aloud: ReadAloud::default(),
            pauses,
            speed,
            engine_id: None,
            range: None,
            range_label: None,
        };
        let export = StartAudioExport::new(start_deps, ExportSettings::default()).run(&RequestContext::new("test"), args).unwrap();
        let started = std::time::Instant::now();
        while jobs.get(&export.id).unwrap().status != ExportStatus::Done {
            assert!(started.elapsed() < EXPORT_LIMIT, "{:?}", jobs.get(&export.id));
            std::thread::sleep(Duration::from_millis(50));
        }
        let path = jobs.record(&export.id).unwrap().file.unwrap();
        let map = read_audiobook(&path).unwrap().map.unwrap();
        let decoded = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&path).args(["-f", "f32le", "-ac", "1", "-ar", "24000", "-"]).output().unwrap();
        assert!(decoded.status.success());
        let samples: Vec<f32> = decoded.stdout.as_chunks().0.iter().map(|sample| f32::from_le_bytes(*sample)).collect();
        assert!((ms(samples.len()) - map.duration_ms as f64).abs() < 100.0, "{} ms, the file says {}", ms(samples.len()), map.duration_ms);
        (samples, map.sentences.iter().map(|mark| (mark.sentence_id(), mark.start_ms())).collect())
    }

    fn clip(&self, book: &Document, sentence_id: SentenceId, pauses: PauseStyle, clip_gap_ms: u32, rate: f32) -> Audio {
        let args = SpeakSentenceArgs {
            document_id: book.id.clone(),
            sentence_id,
            voice_id: VoiceId::new(VOICE),
            rate,
            read_aloud: ReadAloud::default(),
            plan_ahead: false,
            pauses,
            clip_gap_ms,
        };
        WavDecoder.decode(&self.speak.run(&RequestContext::new("test"), args).unwrap().bytes).unwrap()
    }
}

#[test]
#[ignore = "loads the real Kokoro model and runs ffmpeg"]
fn a_finished_audiobook_has_the_quiet_of_the_table() {
    let books = [document(1, MANUAL), document(2, STORY)];
    let listener = listener(&books.each_ref());
    let cases = [(PauseStyle::Short, 100), (PauseStyle::Natural, 100), (PauseStyle::Long, 100), (PauseStyle::Natural, 75), (PauseStyle::Natural, 200)];
    for book in &books {
        for (pauses, percent) in cases {
            let (samples, marks) = listener.export(book, pauses, ExportSpeed::from_percent(percent).unwrap());
            let mut furthest: f64 = 0.0;
            for pair in marks.windows(2) {
                let [(before, _), (_, start_ms)] = pair else { unreachable!() };
                // In the quiet before the first word of the next sentence.
                let at = (*start_ms as f64 * f64::from(RATE) / 1_000.0) as usize;
                let quiet = samples[..at].iter().rev().take_while(|sample| is_quiet(sample)).count()
                    + samples[at..].iter().take_while(|sample| is_quiet(sample)).count();
                let kind = pause_after(book, *before, ReadAloud::default()).unwrap();
                let expected = f64::from(pauses.quiet_ms(kind)) * 100.0 / f64::from(percent);
                furthest = furthest.max((ms(quiet) - expected).abs());
                assert!((ms(quiet) - expected).abs() <= TOLERANCE_MS, "{pauses:?} at {percent} %, after {before}: {} instead of {expected}", ms(quiet));
            }
            println!(
                "audiobook {pauses:?} at {percent} %: {:.1} s, {} pauses, the furthest is {furthest:.0} ms off",
                ms(samples.len()) / 1_000.0,
                marks.len() - 1
            );
        }
    }
}

/// What is heard between two clips: the end of the one, the player's change, the start of the other.
fn heard_between(before: &Audio, after: &Audio, gap_ms: u32, rate: f32) -> f64 {
    let end = before.samples.iter().rev().take_while(|sample| is_quiet(sample)).count();
    let start = after.samples.iter().take_while(|sample| is_quiet(sample)).count();
    ms(end + start) / f64::from(rate) + f64::from(gap_ms)
}

#[test]
#[ignore = "loads the real Kokoro model"]
fn clip_by_clip_it_is_as_quiet_also_with_the_clips_of_an_older_version() {
    let book = document(1, MANUAL);
    let sentences: Vec<SentenceId> = (0..book.sentence_count()).map(SentenceId).collect();
    let (new, old) = (listener(&[&book]), listener(&[&book]));
    fill_with_clips_of_0_5(&old, &book);
    // 0 as on a phone; 240 is more than any web view takes. Where it is more than the pause, the rest is heard, too.
    let cases = [
        (PauseStyle::Natural, 0, 1.0, 0.0),
        (PauseStyle::Natural, 240, 1.0, 0.0),
        (PauseStyle::Long, 240, 2.0, 0.0),
        (PauseStyle::Long, 240, 0.75, 0.0),
        (PauseStyle::Short, 0, 1.0, 0.0),
        (PauseStyle::Short, 240, 1.0, 240.0),
    ];
    for (name, listener) in [("new", &new), ("0.5.1", &old)] {
        for (pauses, gap_ms, rate, more) in cases {
            let clips: Vec<Audio> = sentences.iter().map(|id| listener.clip(&book, *id, pauses, gap_ms, rate)).collect();
            let mut furthest: f64 = 0.0;
            for (index, pair) in clips.windows(2).enumerate() {
                let kind = pause_after(&book, sentences[index], ReadAloud::default()).unwrap();
                let expected = f64::from(pauses.quiet_ms(kind)) / f64::from(rate) + more;
                let heard = heard_between(&pair[0], &pair[1], gap_ms, rate);
                furthest = furthest.max((heard - expected).abs());
                assert!((heard - expected).abs() <= TOLERANCE_MS, "{name}, {pauses:?}, gap {gap_ms}, {rate}x, after {index}: {heard} instead of {expected}");
            }
            println!("clips of {name}, {pauses:?}, gap {gap_ms} ms, {rate}x: the furthest is {furthest:.0} ms off");
        }
    }
}

/// As 0.5.1 made them: the speech library cuts every quiet part to a fifth.
fn fill_with_clips_of_0_5(listener: &Listener, book: &Document) {
    let file = |name: &str| Some(model_dir().join(name).to_str().unwrap().to_string());
    let kokoro = OfflineTtsKokoroModelConfig {
        model: file("model.onnx"),
        voices: file("voices.bin"),
        tokens: file("tokens.txt"),
        lexicon: file("lexicon-us-en.txt"),
        data_dir: file("espeak-ng-data"),
        ..OfflineTtsKokoroModelConfig::default()
    };
    let model = OfflineTtsModelConfig { kokoro, num_threads: 4, provider: Some("cpu".into()), ..OfflineTtsModelConfig::default() };
    let library = OfflineTts::create(&OfflineTtsConfig { model, ..OfflineTtsConfig::default() }).unwrap();
    for (_, sentence) in book.read_in_order(ReadAloud::default()) {
        let cut = GenerationConfig { sid: SPEAKER, ..GenerationConfig::default() };
        let made = library.generate_with_config(sentence.spoken_text(), &cut, None::<fn(&[f32], f32) -> bool>).unwrap();
        let key = AudioKey {
            document_id: book.id.clone(),
            cleaner_version: book.cleaner_version,
            engine_id: listener.engine.id().to_string(),
            voice_id: VoiceId::new(VOICE),
            sentence_id: sentence.id,
            correction: None,
        };
        listener.cache.put(&key, &WavEncoder.encode(&Audio { samples: made.samples().to_vec(), sample_rate: RATE }).unwrap()).unwrap();
    }
}
