//! The words the voice gets, on every way to it, in the app as the shells assemble it.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lectrice_domain::{
    AudioCache, AudioKey, Block, BlockKind, CorrectionChoices, CorrectionStore, Corrections, Document, DocumentId, DocumentMeta, DocumentWriter, ExportFormat,
    ExportSpeed, ExportStatus, PauseStyle, ReadAloud, Sentence, SentenceId, VoiceId, correction_entries, spoken_form,
};

use crate::documents::fakes::{FakeHasher, FakeSplitter, Library, id_for};
use crate::exports::fakes::{CountingDecoder, FakeExporter, MemoryRecordStore};
use crate::exports::{ExportSettings, StartAudioExportArgs};
use crate::services::{Adapters, Services, Settings, SpeechOptions, assemble_with};
use crate::speech::fakes::{CountingEncoder, ENGINE_ID, FakeHelper, GatedEngine, MemoryCache, NoSamples};
use crate::speech::{HelperWait, PrepareArgs, ReadAheadSettings, SpeakSentenceArgs};
use crate::{RequestContext, UseCase};

/// A folder of saved books, each as `<folder>/document.json`, for the test that reads them all.
const LIBRARY_ENV: &str = "LECTRICE_SAVED_BOOKS";
const VOICE: &str = "af_heart";
/// Corrections change the second and the third.
const TEXTS: [&str; 4] = ["Nothing here.", "Henry VIII paid $5 million.", "See Part II.", "The end."];

struct App {
    library: Library,
    engine: Arc<GatedEngine>,
    cache: Arc<MemoryCache>,
    helper: Arc<FakeHelper>,
    services: Services,
}

fn app(read_ahead_minutes: u32, with_helper: bool) -> App {
    let library = Library::new(1);
    let (engine, cache, helper) = (Arc::new(GatedEngine::open()), Arc::new(MemoryCache::default()), Arc::new(FakeHelper::default()));
    let adapters = Adapters {
        hasher: Arc::new(FakeHasher),
        pdf_source: library.source.clone(),
        figure_source: library.source.clone(),
        page_source: None,
        cleaner: library.cleaner.clone(),
        splitter: Arc::new(FakeSplitter),
        reader: library.reader(),
        writer: library.writer(),
        openings: library.openings(),
        waiting_places: library.waiting.clone(),
        corrections: library.corrections.clone(),
        clock: library.clock(),
        speech_engine: Some(engine.clone()),
        speech_engine_load_ms: None,
        audio_cache: cache.clone(),
        audio_retention: cache.clone(),
        audio_encoder: Arc::new(CountingEncoder),
        audio_decoder: Arc::new(CountingDecoder),
        voice_samples: Arc::new(NoSamples),
        exporter: Arc::new(FakeExporter::default()),
        export_records: Arc::new(MemoryRecordStore::default()),
        time_stretch: None,
    };
    let settings = Settings {
        import_max_bytes: 1024,
        default_voice: VoiceId::new(VOICE),
        read_ahead: ReadAheadSettings { read_ahead_minutes, keep_minutes_per_document: 90 },
        export: ExportSettings::default(),
    };
    let helper_wait = HelperWait { grace: Duration::ZERO, cold_grace: Duration::ZERO };
    let options = SpeechOptions { helper: with_helper.then(|| helper.clone() as _), helper_wait, ..SpeechOptions::default() };
    let services = assemble_with(adapters, settings, options).unwrap();
    if with_helper {
        services.speech().unwrap().helper.as_ref().unwrap().start().unwrap();
        helper.connect();
    }
    App { library, engine, cache, helper, services }
}

fn book() -> Document {
    let sentence = |id: u32, text: &str| Sentence { id: SentenceId(id), text: text.into(), page_index: 1, speech_text: None };
    let block = |id: u32, text: &str| Block {
        id,
        kind: BlockKind::Paragraph,
        level: None,
        page_index: 1,
        spoken: true,
        text: None,
        sentences: vec![sentence(id, text)],
        cue: None,
        image: None,
    };
    Document {
        id: id_for(9),
        title: "Tides".into(),
        source_file_name: "tides.pdf".into(),
        page_count: 1,
        cleaner_version: 1,
        pages: Vec::new(),
        toc: Vec::new(),
        blocks: (0..).zip(TEXTS).map(|(id, text)| block(id, text)).collect(),
    }
}

impl App {
    fn add(&self, document: &Document) {
        self.library.store.save(document, b"%PDF-", &DocumentMeta::added(self.library.clock().now())).unwrap();
    }

    fn switch_all(&self, on: bool) {
        self.library.corrections.update(&mut |choices| correction_entries(&choices.clone()).iter().for_each(|entry| choices.switch(&entry.id, on))).unwrap();
    }

    fn corrections(&self) -> Corrections {
        Corrections::chosen(&self.library.corrections.choices())
    }

    fn speak(&self, id: &DocumentId, sentence: SentenceId, plan_ahead: bool) {
        let args = SpeakSentenceArgs {
            document_id: id.clone(),
            sentence_id: sentence,
            voice_id: VoiceId::new(VOICE),
            rate: 1.0,
            read_aloud: ReadAloud::default(),
            plan_ahead,
            pauses: PauseStyle::Short,
            clip_gap_ms: 0,
        };
        self.services.speech().unwrap().speak_sentence.run(&RequestContext::new("test"), args).unwrap();
    }

    fn whole(&self, document: &Document) -> PrepareArgs {
        let last = document.blocks.iter().flat_map(|block| block.sentences.iter().chain(&block.cue)).map(|sentence| sentence.id).max();
        PrepareArgs {
            document_id: document.id.clone(),
            voice_id: VoiceId::new(VOICE),
            read_aloud: ReadAloud::default(),
            from: SentenceId(0),
            to: last.unwrap_or(SentenceId(0)),
        }
    }
}

fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < Duration::from_secs(60), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The sentences of the book that are read and have something to say.
fn read(document: &Document) -> Vec<&Sentence> {
    document.read_in_order(ReadAloud::default()).map(|(_, sentence)| sentence).filter(|sentence| !sentence.is_silent()).collect()
}

type Way = (&'static str, bool, fn(&App, &Document) -> Vec<String>);

/// What the voice, or the helper computer, gets for the whole book, in the order of the book.
const WAYS: [Way; 6] = [
    ("the player", false, |app, document| {
        read(document).iter().for_each(|sentence| app.speak(&document.id, sentence.id, false));
        app.engine.spoken()
    }),
    ("the read-ahead", false, |app, document| {
        let sentences = read(document);
        app.speak(&document.id, sentences[0].id, true);
        wait_until("the read-ahead", || app.engine.spoken().len() == sentences.len());
        app.engine.spoken()
    }),
    ("a prepared range", false, |app, document| {
        let prepare = &app.services.speech().unwrap().prepare;
        prepare.start(app.whole(document)).unwrap();
        wait_until("the range", || !prepare.status(&document.id).running);
        app.engine.spoken()
    }),
    ("an audiobook", false, |app, document| {
        let exports = app.services.exports().unwrap();
        let args = StartAudioExportArgs {
            document_id: document.id.clone(),
            voice_id: VoiceId::new(VOICE),
            format: ExportFormat::M4b,
            read_aloud: ReadAloud::default(),
            pauses: PauseStyle::Short,
            speed: ExportSpeed::NORMAL,
            engine_id: None,
            range: None,
            range_label: None,
        };
        let export = exports.start.run(&RequestContext::new("test"), args).unwrap();
        wait_until("the audiobook", || exports.get.run(&RequestContext::new("test"), export.id.clone()).unwrap().status == ExportStatus::Done);
        app.engine.spoken()
    }),
    ("the helper computer, for the player", true, |app, document| {
        app.speak(&document.id, read(document)[0].id, true);
        assert_eq!(app.engine.spoken().first(), app.helper.made().first().map(|item| &item.text), "the phone, which doesn't wait here");
        app.made_by_helper()
    }),
    ("the helper computer, for a prepared range", true, |app, document| {
        app.services.speech().unwrap().prepare.start_on_helper(app.whole(document)).unwrap();
        app.made_by_helper()
    }),
];

impl App {
    /// It gets a few at a time, and more when those are made.
    fn made_by_helper(&self) -> Vec<String> {
        let mut made = Vec::new();
        loop {
            let items = self.helper.take_made();
            if items.is_empty() {
                return made;
            }
            for item in items {
                self.helper.deliver(&item);
                made.push(item.text);
            }
        }
    }
}

#[test]
fn a_sentence_is_said_alike_on_every_way_to_the_voice() {
    for (way, with_helper, speak) in WAYS {
        for on in [true, false] {
            let (app, document) = (app(1, with_helper), book());
            app.add(&document);
            app.switch_all(on);

            let expected = if on { [TEXTS[0], "Henry the Eighth paid 5 million dollars.", "See Part 2.", TEXTS[3]] } else { TEXTS };

            assert_eq!(speak(&app, &document), expected, "{way}, corrections on: {on}");
        }
    }
}

/// Clips of an older version have the plain names. Those that no correction changes are used as before.
#[test]
fn old_clips_stay_and_a_switch_brings_back_the_ones_it_concerns() {
    let (app, document) = (app(0, false), book());
    app.add(&document);
    let scope = AudioKey {
        document_id: document.id.clone(),
        cleaner_version: 1,
        engine_id: ENGINE_ID.into(),
        voice_id: VoiceId::new(VOICE),
        sentence_id: SentenceId(0),
        correction: None,
    };
    for sentence in read(&document) {
        app.cache.put(&AudioKey { sentence_id: sentence.id, ..scope.clone() }, b"16000:16000").unwrap();
    }
    let speak_all = || read(&document).iter().for_each(|sentence| app.speak(&document.id, sentence.id, true));

    speak_all();
    assert_eq!(app.engine.spoken(), ["Henry the Eighth paid 5 million dollars.", "See Part 2."]);
    speak_all();
    assert_eq!(app.engine.spoken().len(), 2, "both are kept");

    app.library.corrections.update(&mut |choices| choices.switch("rulers", false)).unwrap();
    speak_all();
    assert_eq!(app.engine.spoken()[2..], ["Henry VIII paid 5 million dollars."]);

    app.switch_all(false);
    speak_all();
    app.switch_all(true);
    speak_all();
    assert_eq!(app.engine.spoken().len(), 3, "every reading was there");
}

/// Whoever hands the words of the book to the voice by another way forgets the corrections, and the name of the clip that they make.
#[test]
fn nobody_else_makes_words_for_the_voice() {
    let allowed = [
        // The map of an audiobook and the size of a plan are about the text of the book.
        ("exports/carry_over.rs", "spoken_text()", 1),
        ("exports/plan.rs", "spoken_text()", 1),
        ("exports/run.rs", "spoken_text()", 1),
        ("speech/read_ahead_plan.rs", "spoken_text()", 1),
        // The one way for a sentence of a book, and the app's own sentences.
        ("speech/words.rs", "SpeechRequest {", 1),
        ("speech/voice_sample.rs", "SpeechRequest {", 1),
        ("speech/voice_sample.rs", "speech_text", 1),
    ];
    let mut found = Vec::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut folders = vec![source.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(&source).unwrap().to_string_lossy().replace('\\', "/");
            if path.is_dir() {
                folders.push(path);
            } else if !name.ends_with("tests.rs") && !name.ends_with("fakes.rs") && !name.ends_with("_sim.rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]\nmod tests {").next().unwrap();
                for what in ["spoken_text()", "speech_text", "SpeechRequest {"] {
                    let count = code.matches(what).count();
                    if count > 0 && name != "documents/build.rs" {
                        found.push((name.clone(), what, count));
                    }
                }
            }
        }
    }
    found.sort();
    let mut allowed: Vec<_> = allowed.iter().map(|(name, what, count)| (name.to_string(), *what, *count)).collect();
    allowed.sort();
    assert_eq!(found, allowed);
}

/// The book in pieces that the read-ahead and the helper computer reach the end of.
fn excerpts(document: Document) -> Vec<Document> {
    const EXCERPT_CHARS: usize = 10_000;
    let mut excerpts: Vec<Document> = Vec::new();
    let mut chars = EXCERPT_CHARS;
    let empty = Document { blocks: Vec::new(), ..document.clone() };
    for block in document.blocks {
        if chars >= EXCERPT_CHARS {
            excerpts.push(empty.clone());
            chars = 0;
        }
        chars += block.sentences.iter().map(|sentence| sentence.spoken_text().chars().count()).sum::<usize>();
        excerpts.last_mut().unwrap().blocks.push(block);
    }
    excerpts
}

/// Over a whole library: without corrections the voice gets the text of the book letter for letter, on every way, and with them the
/// corrected one. Says numbers only.
#[test]
#[ignore = "reads a folder of saved books: LECTRICE_SAVED_BOOKS"]
fn a_whole_library_is_said_alike_on_every_way() {
    let folder = std::env::var(LIBRARY_ENV).expect(LIBRARY_ENV);
    let (mut books, mut sentences, mut corrected) = (0, 0, 0);
    for entry in std::fs::read_dir(folder).unwrap() {
        let Ok(bytes) = std::fs::read(entry.unwrap().path().join("document.json")) else { continue };
        books += 1;
        for excerpt in excerpts(serde_json::from_slice(&bytes).unwrap()) {
            let read = read(&excerpt);
            if read.is_empty() {
                continue;
            }
            for on in [false, true] {
                for (way, with_helper, speak) in WAYS {
                    let app = app(60, with_helper);
                    app.add(&excerpt);
                    app.switch_all(on);
                    let corrections = app.corrections();
                    let words =
                        |sentence: &&Sentence| if on { spoken_form(sentence, &corrections).text().to_string() } else { sentence.spoken_text().to_string() };
                    assert!(speak(&app, &excerpt) == read.iter().map(words).collect::<Vec<_>>(), "book {}: {way}, corrections on: {on}", excerpt.id);
                }
            }
            sentences += read.len();
            let all = Corrections::chosen(&CorrectionChoices::default());
            corrected += read.iter().filter(|sentence| spoken_form(sentence, &all).correction().is_some()).count();
        }
    }
    println!("{books} books, {sentences} sentences on {} ways, {corrected} of them corrected", WAYS.len());
}
