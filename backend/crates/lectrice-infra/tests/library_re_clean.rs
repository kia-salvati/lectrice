//! A book's place, bookmarks and own name through a real library and the real PDF reader: when a newer cleaner numbers its sentences
//! anew, and through a backup to another device.

mod pdf_support;
mod pdf_writer;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lectrice_app::backup::{MakeBackup, MakeBackupArgs, RestoreBackup, RestoreBackupArgs, RestoreBackupDeps, RestoreReport};
use lectrice_app::documents::{DocumentDeps, DocumentPipeline, GetDocument, GetDocumentArgs, ImportPdf, ImportPdfArgs, Openings, RestoredPlaces};
use lectrice_app::exports::{ExportDeps, ExportJobs, ExportSettings};
use lectrice_app::{RequestContext, UseCase};
use lectrice_domain::cleaning::RuleBasedCleaner;
use lectrice_domain::{
    AppResult, BackupApp, BackupDevice, BackupSettings, Bookmark, Cancellation, CleanedDocument, CorrectionStore, DamagedBook, Deadline, Document,
    DocumentCleaner, DocumentId, DocumentReader, DocumentWriter, PdfContent, PdfFigureSource, PdfTextSource, SentenceId, Timestamp, WaitingPlaces,
};
use lectrice_infra::{
    CachedLibrary, FfmpegExporter, FsAudioCache, FsCorrectionStore, FsDocumentRepository, FsExportRecordStore, FsWaitingPlaces, PdfiumTextSource,
    SentencexSplitter, Sha256ContentHasher, SystemClock, WavDecoder,
};
use pdf_support::text_source;
use pdf_writer::{PdfWriter, prose};
use tempfile::TempDir;

/// Stands on every page of [`book_of_doubles`].
const DOUBLE: &str = "Yes, the lamp is lit.";

/// The app's cleaner, and a "next version" of it that leaves the first block out, so every sentence gets another id, and [`DOUBLE`] on
/// page 2.
#[derive(Default)]
struct UpdatedCleaner {
    is_newer: AtomicBool,
}

impl DocumentCleaner for UpdatedCleaner {
    fn version(&self) -> u32 {
        RuleBasedCleaner.version() + u32::from(self.is_newer.load(Ordering::SeqCst))
    }

    fn clean(&self, content: PdfContent, deadline: &Deadline, cancellation: &Cancellation) -> AppResult<CleanedDocument> {
        let mut cleaned = RuleBasedCleaner.clean(content, deadline, cancellation)?;
        if self.is_newer.load(Ordering::SeqCst) {
            cleaned.blocks.remove(0);
            cleaned.blocks.retain(|block| block.page_index != 2 || block.spans.iter().all(|span| span.text != DOUBLE));
        }
        Ok(cleaned)
    }
}

/// [`text_source`] as the ports take it.
struct Pdfium(&'static PdfiumTextSource);

impl PdfTextSource for Pdfium {
    fn read_runs(&self, pdf: &[u8], cancellation: &Cancellation) -> AppResult<PdfContent> {
        self.0.read_runs(pdf, cancellation)
    }
}

impl PdfFigureSource for Pdfium {
    fn render_figures(
        &self,
        pdf: &[u8],
        regions: &[lectrice_domain::FigureRegion],
        start: &mut dyn FnMut() -> AppResult<Deadline>,
        cancellation: &Cancellation,
        store: &mut dyn FnMut(usize, lectrice_domain::EncodedImage) -> AppResult<()>,
    ) -> AppResult<Vec<usize>> {
        self.0.render_figures(pdf, regions, start, cancellation, store)
    }
}

fn invented_book() -> Vec<u8> {
    let mut writer = PdfWriter::default();
    for page in 0..4 {
        writer.page(|drawing| {
            for paragraph in 0..4 {
                drawing.lines(72.0, 700.0 - 150.0 * paragraph as f32, 11.0, &prose(page * 10 + paragraph, 5, 80));
            }
        });
    }
    writer.finish()
}

fn text_of(document: &Document, id: SentenceId) -> String {
    let found = document.blocks.iter().flat_map(|block| &block.sentences).find(|sentence| sentence.id == id);
    found.map(|sentence| sentence.text.clone()).expect("the sentence is there")
}

/// A device with a library of its own on disk.
struct Device {
    data_dir: TempDir,
    library: Arc<CachedLibrary<FsDocumentRepository>>,
    cleaner: Arc<UpdatedCleaner>,
    deps: DocumentDeps,
    waiting: Arc<dyn WaitingPlaces>,
    corrections: Arc<dyn CorrectionStore>,
}

fn device() -> Device {
    let data_dir = TempDir::new().unwrap();
    let library = Arc::new(CachedLibrary::new(Arc::new(FsDocumentRepository::new(data_dir.path())), 2));
    let cleaner = Arc::new(UpdatedCleaner::default());
    let pdfium = Arc::new(Pdfium(text_source()));
    let deps = DocumentDeps {
        pipeline: Arc::new(DocumentPipeline::new(pdfium.clone(), pdfium, cleaner.clone(), Arc::new(SentencexSplitter))),
        reader: library.clone(),
        writer: library.clone(),
        retention: Arc::new(FsAudioCache::open(data_dir.path(), 1024).unwrap()),
        clock: Arc::new(SystemClock),
        openings: Arc::new(Openings::default()),
    };
    let waiting = Arc::new(FsWaitingPlaces::new(data_dir.path()));
    let corrections = Arc::new(FsCorrectionStore::new(data_dir.path()));
    Device { waiting, corrections, data_dir, library, cleaner, deps }
}

/// Each page says something of its own, then [`DOUBLE`], then something of its own again.
fn book_of_doubles() -> Vec<u8> {
    let mut writer = PdfWriter::default();
    for page in 0..4 {
        writer.page(|drawing| {
            drawing.lines(72.0, 700.0, 11.0, &prose(page * 10, 5, 80));
            drawing.lines(72.0, 550.0, 11.0, &[DOUBLE.to_string()]);
            drawing.lines(72.0, 400.0, 11.0, &prose(page * 10 + 1, 5, 80));
        });
    }
    writer.finish()
}

fn import_book(device: &Device, file_name: &str) -> DocumentId {
    import_pdf(device, file_name, invented_book())
}

fn import_pdf(device: &Device, file_name: &str, bytes: Vec<u8>) -> DocumentId {
    let restored = RestoredPlaces::new(device.library.clone(), device.library.clone(), device.waiting.clone(), &export_jobs(device));
    let import = ImportPdf::new(Arc::new(Sha256ContentHasher), device.deps.clone(), Arc::new(restored), 1024 * 1024);
    import.run(&RequestContext::new("test"), ImportPdfArgs { file_name: file_name.into(), bytes }).unwrap().summary.id
}

#[test]
fn the_place_the_bookmarks_and_the_own_name_survive_a_newer_cleaner() {
    let device = device();
    let Device { data_dir, library, cleaner, deps, .. } = &device;
    let ctx = RequestContext::new("test");
    let id = import_book(&device, "invented.pdf");
    let before = library.find(&id).unwrap().unwrap();
    let place = SentenceId(before.sentence_count() - 2);
    let listened_at = Timestamp::from_timestamp(77, 0);
    read_until(library.as_ref(), &id, place, listened_at);
    library.set_custom_title(&id, Some("Shore Birds")).unwrap();
    let mark = Bookmark { note: Some("Ebb\nand flood".into()), noted_at: listened_at, ..Bookmark::new(SentenceId(place.0 - 3), listened_at.unwrap()) };
    let marked_text = text_of(&before, mark.sentence_id);
    library
        .update_meta(&id, &mut |meta| {
            meta.bookmarks = vec![mark.clone()];
            Ok(())
        })
        .unwrap();

    cleaner.is_newer.store(true, Ordering::SeqCst);
    let opened = GetDocument::new(deps.clone()).run(&ctx, GetDocumentArgs { id: id.clone() }).unwrap();

    assert_eq!(opened.document.cleaner_version, before.cleaner_version + 1);
    let moved = opened.last_sentence_id.unwrap();
    assert_ne!(moved, place, "the sentences were numbered anew");
    assert_eq!(text_of(&opened.document, moved), text_of(&before, place));
    assert_eq!((opened.listened_at, opened.document.title.as_str()), (listened_at, "Shore Birds"));
    let summary = library.find_summary(&id).unwrap().unwrap();
    assert_eq!((summary.last_sentence_id, summary.listened_at, summary.title.as_str()), (Some(moved), listened_at, "Shore Birds"));
    assert_eq!(library.find(&id).unwrap().unwrap(), opened.document);
    let bookmarks = library.find_meta(&id).unwrap().unwrap().bookmarks;
    assert_ne!(bookmarks[0].sentence_id, mark.sentence_id);
    assert_eq!((bookmarks.len(), text_of(&opened.document, bookmarks[0].sentence_id)), (1, marked_text));
    let stored = std::fs::read_to_string(data_dir.path().join("library").join(id.as_str()).join("document.json")).unwrap();
    assert!(!stored.contains("Shore Birds"), "document.json never holds the own name");
}

/// A place on words that every page says, in a book that is cleaned again and in one that is restored on another device.
#[test]
fn a_place_on_words_that_the_book_repeats_stays_on_its_page() {
    let (device, mut other) = (device(), device());
    let library = &device.library;
    let id = import_pdf(&device, "doubles.pdf", book_of_doubles());
    let before = library.find(&id).unwrap().unwrap();
    let doubles: Vec<SentenceId> =
        before.blocks.iter().flat_map(|block| &block.sentences).filter(|sentence| sentence.text == DOUBLE).map(|sentence| sentence.id).collect();
    assert_eq!(doubles.len(), 4);
    let created_at = Timestamp::from_timestamp(77, 0).unwrap();
    let set = library.update_meta(&id, &mut |meta| {
        meta.last_sentence_id = Some(doubles[1]);
        meta.bookmarks = doubles.iter().map(|sentence_id| Bookmark::new(*sentence_id, created_at)).collect();
        Ok(())
    });
    set.unwrap();
    let make = MakeBackup::new(library.clone(), device.waiting.clone(), device.corrections.clone(), device.deps.openings.clone(), device.deps.clock.clone());
    let app = BackupApp { kind: BackupDevice::Desktop, version: "0.4.0".into() };
    let backup = make.run(&RequestContext::new("test"), MakeBackupArgs { app, settings: BackupSettings::default(), previous: None }).unwrap();

    device.cleaner.is_newer.store(true, Ordering::SeqCst);
    GetDocument::new(device.deps.clone()).run(&RequestContext::new("test"), GetDocumentArgs { id: id.clone() }).unwrap();
    other.cleaner.is_newer.store(true, Ordering::SeqCst);
    restore(&other, &backup.bytes);
    other.waiting = Arc::new(FsWaitingPlaces::new(other.data_dir.path()));
    import_pdf(&other, "doubles.pdf", book_of_doubles());

    for library in [&device.library, &other.library] {
        let (after, meta) = (library.find(&id).unwrap().unwrap(), library.find_meta(&id).unwrap().unwrap());
        let page_of = |id: SentenceId| after.blocks.iter().flat_map(|block| &block.sentences).find(|sentence| sentence.id == id).unwrap().page_index;
        assert_eq!(page_of(meta.last_sentence_id.unwrap()), 2);
        assert_eq!(meta.bookmarks.iter().map(|mark| page_of(mark.sentence_id)).collect::<Vec<_>>(), [1, 2, 3, 4]);
        let texts: Vec<String> = meta.bookmarks.iter().map(|mark| text_of(&after, mark.sentence_id)).collect();
        assert!([0, 2, 3].iter().all(|index| texts[*index] == DOUBLE));
        assert_eq!(texts[1], text_of(&before, SentenceId(doubles[1].0 + 1)), "it goes on right after the words that are gone");
    }
}

fn read_until(library: &dyn DocumentWriter, id: &DocumentId, place: SentenceId, listened_at: Option<Timestamp>) {
    let set = library.update_meta(id, &mut |meta| {
        (meta.last_sentence_id, meta.listened_at) = (Some(place), listened_at);
        Ok(())
    });
    set.unwrap();
}

fn export_jobs(device: &Device) -> Arc<ExportJobs> {
    let data_dir = device.data_dir.path();
    let deps = ExportDeps {
        speech: None,
        reader: device.library.clone(),
        cache: Arc::new(FsAudioCache::open(data_dir, 1024).unwrap()),
        decoder: Arc::new(WavDecoder),
        exporter: Arc::new(FfmpegExporter::new("ffmpeg", data_dir)),
        store: Arc::new(FsExportRecordStore::new(data_dir)),
        clock: Arc::new(SystemClock),
        time_stretch: None,
    };
    Arc::new(ExportJobs::start(deps, ExportSettings::default()).unwrap())
}

fn restore(device: &Device, bytes: &[u8]) -> RestoreReport {
    let service = RestoreBackup::new(RestoreBackupDeps {
        reader: device.library.clone(),
        writer: device.library.clone(),
        waiting: device.waiting.clone(),
        corrections: device.corrections.clone(),
        openings: device.deps.openings.clone(),
        jobs: export_jobs(device),
        clock: Arc::new(SystemClock),
    });
    service.run(&RequestContext::new("test"), RestoreBackupArgs { bytes: bytes.to_vec(), with_settings: false, open_books: Vec::new() }).unwrap()
}

/// The disk or another program damaged the book's `meta.json`, and an update of the app came in between.
#[test]
fn a_damaged_book_is_repaired_by_its_pdf_and_opens_at_its_text() {
    let device = device();
    let library = &device.library;
    let id = import_book(&device, "invented.pdf");
    let before = library.find(&id).unwrap().unwrap();
    let place = SentenceId(before.sentence_count() - 2);
    read_until(library.as_ref(), &id, place, Timestamp::from_timestamp(77, 0));
    library.set_custom_title(&id, Some("Shore Birds")).unwrap();
    let meta_file = device.data_dir.path().join("library").join(id.as_str()).join("meta.json");
    let whole = std::fs::read(&meta_file).unwrap();
    std::fs::write(&meta_file, &whole[..whole.len() - 9]).unwrap();
    let damaged = library.list_damaged().unwrap();
    assert!(damaged == [DamagedBook { id: id.clone(), title: Some("Shore Birds".into()), source_file_name: Some("invented.pdf".into()) }]);
    device.cleaner.is_newer.store(true, Ordering::SeqCst);

    assert_eq!(import_book(&device, "invented.pdf"), id);

    let (after, meta) = (library.find(&id).unwrap().unwrap(), library.find_meta(&id).unwrap().unwrap());
    let moved = meta.last_sentence_id.unwrap();
    assert_ne!(moved, place, "the sentences were numbered anew");
    assert_eq!(text_of(&after, moved), text_of(&before, place));
    assert_eq!((after.title.as_str(), meta.listened_at), ("Shore Birds", Timestamp::from_timestamp(77, 0)));
    assert!(library.list_damaged().unwrap().is_empty());
}

/// From one device to another whose cleaner is newer, before the PDF is there, and the app is started again in between.
#[test]
fn a_restored_place_waits_on_disk_for_its_pdf_under_any_name() {
    let phone = device();
    let id = import_book(&phone, "invented.pdf");
    let before = phone.library.find(&id).unwrap().unwrap();
    let (place, marked) = (SentenceId(before.sentence_count() - 2), SentenceId(before.sentence_count() - 5));
    let listened_at = Timestamp::from_timestamp(77, 0);
    read_until(phone.library.as_ref(), &id, place, listened_at);
    phone.library.set_custom_title(&id, Some("Shore Birds")).unwrap();
    phone
        .library
        .update_meta(&id, &mut |meta| {
            meta.bookmarks = vec![Bookmark { note: Some("Tides".into()), noted_at: listened_at, ..Bookmark::new(marked, listened_at.unwrap()) }];
            Ok(())
        })
        .unwrap();
    let make = MakeBackup::new(phone.library.clone(), phone.waiting.clone(), phone.corrections.clone(), phone.deps.openings.clone(), phone.deps.clock.clone());
    let app = BackupApp { kind: BackupDevice::Android, version: "0.2.0".into() };
    let backup = make.run(&RequestContext::new("test"), MakeBackupArgs { app, settings: BackupSettings::default(), previous: None }).unwrap();

    let mut desktop = device();
    desktop.cleaner.is_newer.store(true, Ordering::SeqCst);
    assert_eq!(restore(&desktop, &backup.bytes).books_waiting, 1);
    let files: Vec<_> = std::fs::read_dir(desktop.data_dir.path()).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    assert!(files.contains(&"waiting-places.json".to_string()) && !files.contains(&"library".to_string()), "{files:?}");
    desktop.waiting = Arc::new(FsWaitingPlaces::new(desktop.data_dir.path()));
    assert_eq!(import_book(&desktop, "Another Name.pdf"), id);

    let after = desktop.library.find(&id).unwrap().unwrap();
    let meta = desktop.library.find_meta(&id).unwrap().unwrap();
    assert_ne!(meta.last_sentence_id, Some(place), "the sentences have other numbers there");
    assert_eq!(text_of(&after, meta.last_sentence_id.unwrap()), text_of(&before, place));
    assert_eq!((meta.listened_at, after.title.as_str()), (listened_at, "Shore Birds"));
    assert_eq!((text_of(&after, meta.bookmarks[0].sentence_id), meta.bookmarks[0].note.as_deref()), (text_of(&before, marked), Some("Tides")));
    assert!(desktop.waiting.all().unwrap().is_empty());
    std::fs::write(desktop.data_dir.path().join("waiting-places.json"), "{ damaged").unwrap();
    assert!(desktop.waiting.all().unwrap().is_empty(), "a damaged file keeps nothing from working");
    desktop.waiting.update(&mut |waiting| waiting.clear()).unwrap();
    let kept = std::fs::read_to_string(desktop.data_dir.path().join("waiting-places.damaged.json")).unwrap();
    assert_eq!(kept, "{ damaged", "and isn't written over");
    assert_eq!(desktop.waiting.forget_all().unwrap(), 0);
    assert!(!desktop.data_dir.path().join("waiting-places.damaged.json").exists(), "but goes when the person wants all of it gone");
}
