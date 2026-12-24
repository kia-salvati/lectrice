//! Removing, restoring and purging books, and the storage numbers, with fakes and without a speech engine.

use std::sync::Arc;

use lectrice_domain::{
    AudioCache, AudioExport, AudioKey, BackupBook, BackupBookmark, BackupPlace, ContentHasher, DocumentId, DocumentWriter, ErrorName, ExportFormat, ExportId,
    ExportLocation, ExportRecord, ExportRecordStore, ExportSpeed, ExportStage, ExportStatus, PlaceAnchor, ReadAloud, SentenceId, VoiceId, WaitingPlaces,
};

use super::*;
use crate::documents::fakes::{FakeHasher, FakeSplitter, Library, PDF_BYTES, Step, at, id_for};
use crate::documents::{GetDocument, GetDocumentArgs, ImportPdf, ImportPdfArgs, RestoredPlaces};
use crate::exports::fakes::{CountingDecoder, FakeExporter, MemoryRecordStore};
use crate::exports::{ExportDeps, ExportJobs, ExportSettings};
use crate::services::{Adapters, Settings, assemble, purge_removed_at_start};
use crate::speech::ReadAheadSettings;
use crate::speech::fakes::{CountingEncoder, MemoryCache};
use crate::{RequestContext, UseCase};

struct Setup {
    library: Library,
    cache: Arc<MemoryCache>,
    exporter: Arc<FakeExporter>,
    jobs: Arc<ExportJobs>,
}

fn setup_with(store: Arc<MemoryRecordStore>) -> Setup {
    let library = Library::new(1);
    let cache = Arc::new(MemoryCache::default());
    let exporter = Arc::new(FakeExporter::default());
    let deps = ExportDeps {
        speech: None,
        reader: library.reader(),
        cache: cache.clone(),
        decoder: Arc::new(CountingDecoder),
        exporter: exporter.clone(),
        store,
        clock: library.clock(),
        time_stretch: None,
    };
    let jobs = Arc::new(ExportJobs::start(deps, ExportSettings::default()).unwrap());
    Setup { library, cache, exporter, jobs }
}

fn setup() -> Setup {
    setup_with(Arc::default())
}

fn ctx() -> RequestContext {
    RequestContext::new("test")
}

fn clip_key(document_id: &DocumentId, sentence: u32) -> AudioKey {
    AudioKey {
        document_id: document_id.clone(),
        cleaner_version: 1,
        engine_id: "engine".into(),
        voice_id: VoiceId::new("af_heart"),
        sentence_id: SentenceId(sentence),
    }
}

fn record(id: &str, document_id: DocumentId, status: ExportStatus, file_bytes: Option<u64>) -> ExportRecord {
    let path = format!("/exports/{id}.m4b");
    let done = status == ExportStatus::Done;
    ExportRecord {
        export: AudioExport {
            id: ExportId::new(id),
            document_id,
            voice_id: VoiceId::new("af_heart"),
            format: ExportFormat::M4b,
            speed: ExportSpeed::NORMAL,
            engine_id: "engine".into(),
            range: None,
            range_label: None,
            title: "Fake Book".into(),
            status,
            paused_by: None,
            stage: ExportStage::Parts,
            error: None,
            sentences_done: 0,
            sentences_total: 4,
            parts_done: 0,
            parts_total: 1,
            estimated_seconds_left: None,
            file_bytes,
            duration_seconds: None,
            location: done.then(|| ExportLocation::AppStorage { path: path.clone().into() }),
            waiting_for_engine: false,
            waiting_for_other_speech: false,
        },
        read_aloud: ReadAloud::default(),
        created_at: at(10),
        file: done.then(|| path.into()),
        parts: Vec::new(),
        chapters: Vec::new(),
        source_samples: 0,
        sentences: Vec::new(),
        marked_parts: 0,
        text: None,
    }
}

fn remove(setup: &Setup, id: &DocumentId) -> lectrice_domain::AppResult<()> {
    RemoveDocument::new(setup.library.reader(), setup.library.writer(), setup.library.clock(), None, Arc::default(), setup.library.openings())
        .run(&ctx(), id.clone())
}

fn undo(setup: &Setup, id: &DocumentId) -> lectrice_domain::AppResult<lectrice_domain::DocumentSummary> {
    let library = &setup.library;
    RestoreDocument::new(library.reader(), library.writer(), library.openings(), restored(setup)).run(&ctx(), id.clone())
}

fn restored(setup: &Setup) -> Arc<RestoredPlaces> {
    setup.library.restored_places_with(&setup.jobs)
}

fn purge(setup: &Setup, delete_exports_for: Vec<DocumentId>) -> PurgeReport {
    let service = PurgeRemovedDocuments::new(setup.library.reader(), setup.library.writer(), setup.cache.clone(), setup.jobs.clone(), setup.library.openings());
    service.run(&ctx(), PurgeRemovedDocumentsArgs { delete_exports_for }).unwrap()
}

#[test]
fn a_removed_book_is_hidden_until_it_is_restored_with_its_position() {
    let setup = setup();
    let id = setup.library.add_book();
    setup.library.store.set_position(&id, 2);

    remove(&setup, &id).unwrap();

    let reader = setup.library.reader();
    assert_eq!(reader.list_recent(Default::default()).unwrap().total, 0);
    let get = GetDocument::new(setup.library.deps());
    assert_eq!(get.run(&ctx(), GetDocumentArgs { id: id.clone() }).unwrap_err().primary(), ErrorName::DocumentNotFound);
    assert_eq!(remove(&setup, &id).unwrap_err().primary(), ErrorName::DocumentNotFound, "already removed");

    let restored = undo(&setup, &id).unwrap();

    assert_eq!(restored.last_sentence_id, Some(SentenceId(2)));
    assert_eq!(reader.list_recent(Default::default()).unwrap().total, 1);
    let unknown = undo(&setup, &id_for(9));
    assert_eq!(unknown.unwrap_err().primary(), ErrorName::DocumentNotFound);
}

#[test]
fn a_purge_deletes_the_book_and_its_audio_and_keeps_its_finished_exports() {
    let store = Arc::new(MemoryRecordStore::default());
    store.save(&record("kept", id_for(1), ExportStatus::Done, Some(10))).unwrap();
    store.save(&record("unfinished", id_for(1), ExportStatus::Paused, None)).unwrap();
    let setup = setup_with(store.clone());
    let id = setup.library.add_book();
    let other = id_for(7);
    for key in [clip_key(&id, 0), clip_key(&id, 1), clip_key(&other, 0)] {
        setup.cache.put(&key, b"clip").unwrap();
    }
    remove(&setup, &id).unwrap();

    let report = purge(&setup, Vec::new());

    assert_eq!(report, PurgeReport { documents: 1, failed: 0, exports_cancelled: 1, exports_deleted: 0, clips: 2 });
    assert!(!setup.library.store.contains(&id));
    assert_eq!(setup.cache.keys(), [clip_key(&other, 0)]);
    let listed = setup.jobs.list_all();
    assert_eq!(listed.iter().map(|export| (export.id.as_str(), export.title.as_str())).collect::<Vec<_>>(), [("kept", "Fake Book")]);
    assert!(store.get(&ExportId::new("unfinished")).is_none());
    assert_eq!(purge(&setup, Vec::new()).documents, 0, "nothing left to purge");
}

#[test]
fn a_purge_deletes_finished_exports_only_when_asked() {
    let store = Arc::new(MemoryRecordStore::default());
    store.save(&record("done", id_for(1), ExportStatus::Done, Some(10))).unwrap();
    let setup = setup_with(store);
    let id = setup.library.add_book();
    remove(&setup, &id).unwrap();

    let report = purge(&setup, vec![id]);

    assert_eq!(report.exports_deleted, 1);
    assert_eq!(setup.exporter.deleted(), [std::path::PathBuf::from("/exports/done.m4b")]);
    assert!(setup.jobs.list_all().is_empty());
}

#[test]
fn clearing_a_books_audio_keeps_the_book_and_other_books_audio() {
    let setup = setup();
    let id = setup.library.add_book();
    let other = id_for(7);
    for key in [clip_key(&id, 0), clip_key(&other, 0)] {
        setup.cache.put(&key, b"clip").unwrap();
    }

    let eviction = ClearDocumentAudio::new(setup.cache.clone()).run(&ctx(), id.clone()).unwrap();

    assert_eq!(eviction.evicted_clips(), 1);
    assert_eq!(setup.cache.keys(), [clip_key(&other, 0)]);
    assert!(setup.library.store.contains(&id));
}

#[test]
fn storage_usage_counts_books_their_audio_and_exports_in_app_storage() {
    let store = Arc::new(MemoryRecordStore::default());
    store.save(&record("in-app", id_for(1), ExportStatus::Done, Some(300))).unwrap();
    let mut shared = record("shared", id_for(1), ExportStatus::Done, Some(900));
    shared.export.location = Some(ExportLocation::Shared { uri: "content://x".into() });
    store.save(&shared).unwrap();
    let setup = setup_with(store);
    let id = setup.library.add_book();
    setup.cache.put(&clip_key(&id, 0), b"twelve bytes").unwrap();
    setup.cache.put(&clip_key(&id_for(7), 0), b"abc").unwrap();

    let usage = GetStorageUsage::new(setup.library.reader(), setup.cache.clone(), setup.jobs.clone(), setup.exporter.clone()).run(&ctx(), ()).unwrap();

    let pdf_bytes = crate::documents::fakes::PDF_BYTES.len() as u64;
    assert_eq!((usage.library_documents, usage.library_bytes), (1, pdf_bytes));
    assert_eq!((usage.cache_bytes, usage.export_files, usage.export_bytes), (15, 1, 300));
    assert_eq!(usage.documents, [DocumentUsage { document_id: id.clone(), library_bytes: pdf_bytes, cache_bytes: 12 }]);
    assert_eq!(setup.cache.refreshes(), 1);

    remove(&setup, &id).unwrap();
    let after = GetStorageUsage::new(setup.library.reader(), setup.cache.clone(), setup.jobs.clone(), setup.exporter.clone()).run(&ctx(), ()).unwrap();
    assert!(after.documents.is_empty(), "removed books are left out");
}

#[test]
fn clearing_the_cache_deletes_every_clip() {
    let setup = setup();
    setup.cache.put(&clip_key(&id_for(1), 0), b"clip").unwrap();
    setup.cache.put(&clip_key(&id_for(2), 0), b"clip").unwrap();

    let eviction = ClearAudioCache::new(setup.cache.clone()).run(&ctx(), ()).unwrap();

    assert_eq!((eviction.evicted_clips(), eviction.freed_bytes), (2, 8));
    assert!(setup.cache.keys().is_empty());
}

/// Without a speech engine, exports are still loaded and listed; queued ones wait for an engine.
#[test]
fn without_an_engine_exports_are_kept_and_listed() {
    let store = Arc::new(MemoryRecordStore::default());
    let mut queued = record("queued", id_for(1), ExportStatus::Paused, None);
    queued.export.paused_by = Some(lectrice_domain::PauseReason::System);
    store.save(&queued).unwrap();
    let setup = setup_with(store);

    let active = setup.jobs.resume_all().unwrap();

    assert_eq!((active.len(), active[0].status, active[0].waiting_for_engine), (1, ExportStatus::Queued, true));
}

/// A book removed just before the app stopped is purged when the app starts, with its exports kept; assembling alone
/// (an engine reload) keeps it, so its undo still works.
#[test]
fn removed_books_are_purged_at_app_start_but_not_by_assembling() {
    let library = Library::new(1);
    let id = library.add_book();
    library.store.set_removed(&id, Some(at(5))).unwrap();
    let store = Arc::new(MemoryRecordStore::default());
    store.save(&record("kept", id.clone(), ExportStatus::Done, Some(1))).unwrap();
    let cache = Arc::new(MemoryCache::default());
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
        clock: library.clock(),
        speech_engine: None,
        speech_engine_load_ms: None,
        audio_cache: cache.clone(),
        audio_retention: cache,
        audio_encoder: Arc::new(CountingEncoder),
        audio_decoder: Arc::new(CountingDecoder),
        voice_samples: Arc::new(NoSamples),
        exporter: Arc::new(FakeExporter::default()),
        export_records: store.clone(),
        time_stretch: None,
    };
    let settings = Settings {
        import_max_bytes: 1024,
        default_voice: VoiceId::new("af_heart"),
        read_ahead: ReadAheadSettings { read_ahead_minutes: 1, keep_minutes_per_document: 60 },
        export: ExportSettings::default(),
    };

    let services = assemble(adapters, settings).unwrap();
    assert!(library.store.contains(&id));

    purge_removed_at_start(&services).unwrap();

    assert!(!library.store.contains(&id));
    assert!(store.get(&ExportId::new("kept")).is_some());
    assert!(services.speech.is_none() && services.exports.is_none());
    assert_eq!(services.documents.current_cleaner_version(), 1);
    assert_eq!(services.library.list_all_exports.run(&ctx(), ()).unwrap().len(), 1);
}

struct NoSamples;

impl lectrice_domain::VoiceSampleCache for NoSamples {
    fn get(&self, _key: &lectrice_domain::VoiceSampleKey) -> lectrice_domain::AppResult<Option<Vec<u8>>> {
        Ok(None)
    }

    fn put(&self, _key: &lectrice_domain::VoiceSampleKey, _bytes: &[u8]) -> lectrice_domain::AppResult<()> {
        Ok(())
    }
}

fn rename(setup: &Setup, id: &DocumentId, title: Option<&str>) -> lectrice_domain::AppResult<lectrice_domain::DocumentSummary> {
    let service = RenameDocument::new(setup.library.reader(), setup.library.writer(), setup.jobs.clone());
    service.run(&ctx(), RenameDocumentArgs { id: id.clone(), title: title.map(String::from) })
}

#[test]
fn a_book_gets_a_name_of_its_own_and_its_old_one_back() {
    let store = Arc::new(MemoryRecordStore::default());
    let id = id_for(1);
    for (export, status) in [("a", ExportStatus::Paused), ("b", ExportStatus::Done)] {
        store.save(&record(export, id.clone(), status, None)).unwrap();
    }
    let setup = setup_with(store.clone());
    assert_eq!(setup.library.add_book(), id);
    let export_titles = || ["a", "b"].map(|export| store.get(&ExportId::new(export)).unwrap().export.title);

    let renamed = rename(&setup, &id, Some("  Shore\u{202e}  Birds\n")).unwrap();

    assert_eq!((renamed.title.as_str(), renamed.pdf_title.as_str()), ("Shore Birds", "Fake Book"));
    assert_eq!(setup.library.reader().find(&id).unwrap().unwrap().title, "Shore Birds");
    assert_eq!(setup.library.store.document(&id).unwrap().title, "Fake Book", "the document keeps the PDF's title");
    assert_eq!(export_titles(), ["Shore Birds", "Fake Book"]);

    assert_eq!(rename(&setup, &id, None).unwrap().title, "Fake Book");
    assert_eq!(export_titles(), ["Fake Book", "Fake Book"]);
}

#[test]
fn a_name_must_have_something_to_see_and_a_long_one_is_cut() {
    let setup = setup();
    let id = setup.library.add_book();
    rename(&setup, &id, Some("Kept")).unwrap();

    for empty in ["", "  ", "\u{200b}\u{2066}"] {
        assert_eq!(rename(&setup, &id, Some(empty)).unwrap_err().primary(), ErrorName::RequestInvalid);
    }

    assert_eq!(setup.library.store.summary(&id).unwrap().title, "Kept");
    assert_eq!(rename(&setup, &id, Some(&"é".repeat(500))).unwrap().title, "é".repeat(200));
    assert_eq!(rename(&setup, &id_for(9), Some("X")).unwrap_err().primary(), ErrorName::DocumentNotFound);
}

#[test]
fn undoing_a_removal_brings_back_the_name_and_the_place_with_its_time() {
    let setup = setup();
    let id = setup.library.add_book();
    rename(&setup, &id, Some("Shore Birds")).unwrap();
    setup.library.store.save_place(&id, 2, Some(at(50)));
    let before = setup.library.store.summary(&id);

    remove(&setup, &id).unwrap();
    assert_eq!(rename(&setup, &id, Some("Hidden")).unwrap_err().primary(), ErrorName::DocumentNotFound);
    let restored = undo(&setup, &id).unwrap();

    assert_eq!(Some(restored), before);
}

/// Opens the outdated book on a thread of its own, runs `meanwhile` in the middle of its cleaning, and gives what the opening came to.
fn while_it_is_cleaned_again(setup: &Setup, id: &DocumentId, meanwhile: impl FnOnce()) -> lectrice_domain::AppResult<()> {
    setup.library.cleaner.set_version(2);
    let (reached, has_reached) = std::sync::mpsc::channel();
    let (go_on, may_go_on) = std::sync::mpsc::channel::<()>();
    let may_go_on = std::sync::Mutex::new(may_go_on);
    setup.library.hook.set(move |step| {
        if step == Step::Cleaning && reached.send(()).is_ok() {
            let _ = may_go_on.lock().unwrap().recv_timeout(std::time::Duration::from_millis(300));
        }
    });
    let outcome = std::thread::scope(|scope| {
        let get = GetDocument::new(setup.library.deps());
        let opening = scope.spawn(move || get.run(&ctx(), GetDocumentArgs { id: id.clone() }).map(drop));
        has_reached.recv().unwrap();
        meanwhile();
        drop(go_on);
        opening.join().unwrap()
    });
    setup.library.hook.clear();
    outcome
}

#[test]
fn a_book_deleted_while_it_is_cleaned_again_stays_deleted() {
    let setup = setup();
    let id = setup.library.add_book();

    let opened = while_it_is_cleaned_again(&setup, &id, || {
        remove(&setup, &id).unwrap();
        assert_eq!(purge(&setup, Vec::new()).documents, 1);
    });

    assert!(!setup.library.store.contains(&id));
    assert_eq!(opened.unwrap_err().primary(), ErrorName::DocumentNotFound);
    assert_eq!(setup.library.store.image_count(), 0);
}

#[test]
fn a_book_removed_while_it_is_cleaned_again_comes_back_with_its_old_text() {
    let setup = setup();
    let id = setup.library.add_book();
    setup.library.store.set_position(&id, 2);
    let before = setup.library.store.document(&id);

    let opened = while_it_is_cleaned_again(&setup, &id, || remove(&setup, &id).unwrap());

    assert_eq!(opened.unwrap_err().primary(), ErrorName::DocumentNotFound);
    assert_eq!(undo(&setup, &id).unwrap().last_sentence_id, Some(SentenceId(2)));
    assert_eq!(setup.library.store.document(&id), before);
    let get = GetDocument::new(setup.library.deps());
    assert_eq!(get.run(&ctx(), GetDocumentArgs { id }).unwrap().document.cleaner_version, 2, "the next opening cleans it");
}

#[test]
fn a_purge_leaves_a_book_alone_that_came_back() {
    let setup = setup();
    let id = setup.library.add_book();
    remove(&setup, &id).unwrap();
    std::thread::scope(|scope| {
        let opening = setup.library.openings();
        let import = opening.enter(&id, &Default::default()).unwrap();
        let purging = scope.spawn(|| purge(&setup, Vec::new()));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!purging.is_finished(), "it waits for who works on the book");
        setup.library.store.set_removed(&id, None).unwrap();
        drop(import);
        assert_eq!(purging.join().unwrap(), PurgeReport::default());
    });
    assert!(setup.library.store.contains(&id));
}

/// A place, a bookmark and a name for the fake book, as a restore leaves them when the book isn't in the library.
fn restored_place(id: &DocumentId) -> BackupBook {
    let anchor = |sentence| PlaceAnchor { sentence_id: SentenceId(sentence), page_index: 1, text_hash: "0000abcd".into(), cleaner_version: 9, around: None };
    BackupBook {
        id: id.clone(),
        title: "Shore Birds".into(),
        custom_title: true,
        last_opened_at: at(1_000),
        place: Some(BackupPlace { anchor: anchor(3), listened_at: Some(at(1_000)) }),
        bookmarks: vec![BackupBookmark { anchor: anchor(1), created_at: at(900), note: Some("Tides".into()), noted_at: Some(at(950)) }],
    }
}

/// A backup was restored in the seconds in which a removed book can still come back.
#[test]
fn places_restored_while_a_book_was_removed_come_back_with_it() {
    type ComesBack = fn(&Setup, &DocumentId);
    let by_undo: ComesBack = |setup, id| {
        assert_eq!(undo(setup, id).unwrap().title, "Shore Birds");
    };
    let by_import: ComesBack = |setup, id| {
        let import = ImportPdf::new(Arc::new(SameId(id.clone())), setup.library.deps(), restored(setup), 1024);
        let args = ImportPdfArgs { file_name: "Book.pdf".into(), bytes: PDF_BYTES.to_vec() };
        let imported = import.run(&ctx(), args).unwrap();
        assert!(imported.already_in_library && imported.summary.title == "Shore Birds" && imported.summary.listened_at == Some(at(1_000)));
    };
    let at_the_next_start: ComesBack = |setup, id| {
        setup.library.store.set_removed(id, None).unwrap();
        let start = DeleteUnfinishedImports::new(setup.library.writer(), restored(setup));
        start.run(&ctx(), std::time::Duration::ZERO).unwrap();
    };
    for comes_back in [by_undo, by_import, at_the_next_start] {
        let store = Arc::new(MemoryRecordStore::default());
        store.save(&record("paused", id_for(1), ExportStatus::Paused, None)).unwrap();
        let setup = setup_with(store.clone());
        let id = setup.library.add_book();
        remove(&setup, &id).unwrap();
        setup.library.waiting.update(&mut |waiting| waiting.push(restored_place(&id))).unwrap();

        comes_back(&setup, &id);

        let meta = setup.library.reader().find_meta(&id).unwrap().unwrap();
        assert_eq!((meta.listened_at, meta.custom_title.as_deref()), (Some(at(1_000)), Some("Shore Birds")));
        assert_eq!(meta.bookmarks.iter().map(|mark| mark.note.as_deref()).collect::<Vec<_>>(), [Some("Tides")]);
        assert!(setup.library.waiting.all().unwrap().is_empty());
        assert_eq!(setup.jobs.list_all()[0].title, "Shore Birds", "its unfinished export takes the name along");
    }
}

/// Every PDF is the book of this id.
struct SameId(DocumentId);

impl ContentHasher for SameId {
    fn document_id(&self, _pdf: &[u8]) -> lectrice_domain::AppResult<DocumentId> {
        Ok(self.0.clone())
    }
}
