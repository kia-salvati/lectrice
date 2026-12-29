//! In-memory fakes of the domain ports for the use-case tests.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lectrice_domain::{
    AppError, AppResult, AudioRetention, BackupBook, BlockId, BlockKind, BookLength, BoundingBox, Cancellation, CleanedBlock, CleanedDocument, Clock,
    ContentHasher, DamagedBook, DamagedDocument, Deadline, Document, DocumentBytes, DocumentCleaner, DocumentId, DocumentMeta, DocumentReader, DocumentSummary,
    DocumentWriter, EncodedImage, ErrorName, FigureImage, FigureRegion, ImageFormat, ImageId, ListOptions, Page, PdfContent, PdfFigureSource, PdfTextSource,
    PendingFigures, SentenceId, SentenceSplitter, TextSpan, Timestamp, WaitingPlaces,
};

use super::deps::DocumentDeps;
use super::openings::Openings;
use super::pipeline::{DocumentPipeline, ProcessedPdf, summarize};
use super::waiting::RestoredPlaces;
use crate::corrections::fakes::MemoryCorrections;
use crate::exports::fakes::{CountingDecoder, FakeExporter, MemoryRecordStore};
use crate::exports::{ExportDeps, ExportJobs, ExportSettings};
use crate::speech::fakes::MemoryCache;

pub(crate) const PDF_BYTES: &[u8] = b"%PDF-1.7 a small fake book";

pub(crate) fn at(seconds: i64) -> Timestamp {
    Timestamp::from_timestamp(seconds, 0).unwrap()
}

pub(crate) fn id_for(n: u8) -> DocumentId {
    DocumentId::parse(&format!("{n:064x}")).unwrap()
}

/// Same bytes, same id; different bytes almost surely a different one. Not SHA-256 (that is the adapter's job).
pub(crate) struct FakeHasher;

impl ContentHasher for FakeHasher {
    fn document_id(&self, pdf: &[u8]) -> AppResult<DocumentId> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        pdf.hash(&mut hasher);
        DocumentId::parse(&format!("{:064x}", hasher.finish()))
    }
}

/// Ends a sentence after `.`, `!` or `?`; ranges exclude surrounding whitespace.
pub(crate) struct FakeSplitter;

impl SentenceSplitter for FakeSplitter {
    fn split(&self, text: &str) -> Vec<Range<usize>> {
        let mut ranges = Vec::new();
        let mut start = 0;
        for (index, character) in text.char_indices() {
            if matches!(character, '.' | '!' | '?') {
                push_trimmed(text, start..index + 1, &mut ranges);
                start = index + 1;
            }
        }
        push_trimmed(text, start..text.len(), &mut ranges);
        ranges
    }
}

/// The same, but a test can do something in the middle of it.
struct HookedSplitter(Hook);

impl SentenceSplitter for HookedSplitter {
    fn split(&self, text: &str) -> Vec<Range<usize>> {
        self.0.reach(Step::Splitting);
        FakeSplitter.split(text)
    }
}

fn push_trimmed(text: &str, range: Range<usize>, ranges: &mut Vec<Range<usize>>) {
    let piece = &text[range.clone()];
    let trimmed = piece.trim();
    if trimmed.is_empty() {
        return;
    }
    let start = range.start + (piece.len() - piece.trim_start().len());
    ranges.push(start..start + trimmed.len());
}

#[derive(Default)]
pub(crate) struct FakeSource {
    calls: AtomicUsize,
    drawings: AtomicUsize,
    undrawable: Mutex<Vec<u32>>,
    crashes: AtomicBool,
    failure: Mutex<Option<ErrorName>>,
    hook: Hook,
}

/// The steps of an import, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Reading,
    Cleaning,
    /// At each text of the document.
    Splitting,
    /// The figures wait until the reader is free.
    Waiting,
    /// After the first figure was stored.
    Drawing,
    Saving,
    /// The book is written, the import hasn't returned yet.
    Saved,
    /// A place in the book is about to be written.
    Updating,
    /// The text or the summary of a book was just read.
    Read,
}

type StepHook = Arc<dyn Fn(Step) + Send + Sync>;

/// Runs a test's code in the middle of a step.
#[derive(Clone, Default)]
pub(crate) struct Hook(Arc<Mutex<Option<StepHook>>>);

impl Hook {
    pub fn set(&self, hook: impl Fn(Step) + Send + Sync + 'static) {
        *self.0.lock().unwrap() = Some(Arc::new(hook));
    }

    pub fn clear(&self) {
        *self.0.lock().unwrap() = None;
    }

    fn reach(&self, step: Step) {
        let hook = self.0.lock().unwrap().clone();
        if let Some(hook) = hook {
            hook(step);
        }
    }
}

impl FakeSource {
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    pub fn drawings(&self) -> usize {
        self.drawings.load(Ordering::SeqCst)
    }

    /// The figures on these pages end the reader, which leaves them to another try.
    pub fn set_undrawable(&self, pages: &[u32]) {
        *self.undrawable.lock().unwrap() = pages.to_vec();
    }

    /// Every read fails with `failure`, until it is `None` again.
    pub fn fail_with(&self, failure: Option<ErrorName>) {
        *self.failure.lock().unwrap() = failure;
    }

    pub fn crash_while_drawing(&self) {
        self.crashes.store(true, Ordering::SeqCst);
    }
}

impl PdfTextSource for FakeSource {
    fn read_runs(&self, _pdf: &[u8], cancellation: &Cancellation) -> AppResult<PdfContent> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.hook.reach(Step::Reading);
        cancellation.check()?;
        self.failure.lock().unwrap().map_or_else(|| Ok(PdfContent::default()), |name| Err(AppError::new(name)))
    }
}

/// Each figure is "rendered" as wide as the number of its page.
impl PdfFigureSource for FakeSource {
    fn render_figures(
        &self,
        _pdf: &[u8],
        regions: &[FigureRegion],
        start: &mut dyn FnMut() -> AppResult<Deadline>,
        cancellation: &Cancellation,
        store: &mut dyn FnMut(usize, EncodedImage) -> AppResult<()>,
    ) -> AppResult<Vec<usize>> {
        if regions.is_empty() {
            return Ok(Vec::new());
        }
        self.hook.reach(Step::Waiting);
        cancellation.check()?;
        if start()?.is_over() {
            return Ok((0..regions.len()).collect());
        }
        self.drawings.fetch_add(1, Ordering::SeqCst);
        assert!(!self.crashes.load(Ordering::SeqCst), "the reader takes the app down");
        let undrawable = self.undrawable.lock().unwrap().clone();
        let (left, drawn): (Vec<_>, Vec<_>) = (0..regions.len()).partition(|&index| undrawable.contains(&regions[index].pdf_page));
        for index in drawn {
            let page = regions[index].pdf_page;
            store(index, EncodedImage { id: ImageId::from_digest(&[page as u8; 32], ImageFormat::Png), width: page, height: 20, bytes: vec![page as u8] })?;
            self.hook.reach(Step::Drawing);
            cancellation.check()?;
        }
        Ok(left)
    }
}

/// Always returns a heading, a two-sentence paragraph and a code block: 5 sentence ids with the cue. Then the figures, if
/// any, each on a page of its own.
pub(crate) struct FakeCleaner {
    version: AtomicU32,
    calls: AtomicUsize,
    figures: AtomicU32,
    hook: Hook,
}

impl FakeCleaner {
    pub fn new(version: u32, hook: Hook) -> Self {
        Self { version: AtomicU32::new(version), calls: AtomicUsize::new(0), figures: AtomicU32::new(0), hook }
    }

    pub fn set_figures(&self, figures: u32) {
        self.figures.store(figures, Ordering::SeqCst);
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    pub fn set_version(&self, version: u32) {
        self.version.store(version, Ordering::SeqCst);
    }
}

fn cleaned_block(kind: BlockKind, page_index: u32, text: &str) -> CleanedBlock {
    CleanedBlock { kind, level: None, page_index, spans: vec![TextSpan { text: text.to_string(), page_index, spoken: true }], figure: None }
}

fn figure_block(page: u32) -> CleanedBlock {
    let bbox = BoundingBox { left: 0.0, bottom: 0.0, right: 30.0, top: 20.0 };
    let region = FigureRegion { pdf_page: page, bbox, quarter_turns: 0, column_share: 0.5 };
    CleanedBlock { kind: BlockKind::Figure, level: None, page_index: page, spans: Vec::new(), figure: Some(region) }
}

impl DocumentCleaner for FakeCleaner {
    fn version(&self) -> u32 {
        self.version.load(Ordering::SeqCst)
    }

    fn clean(&self, _content: PdfContent, _deadline: &Deadline, cancellation: &Cancellation) -> AppResult<CleanedDocument> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.hook.reach(Step::Cleaning);
        cancellation.check()?;
        let mut blocks = vec![
            cleaned_block(BlockKind::Heading, 1, "Intro"),
            cleaned_block(BlockKind::Paragraph, 1, "One. Two."),
            cleaned_block(BlockKind::Code, 2, "let x = 1;"),
        ];
        blocks.extend((1..=self.figures.load(Ordering::SeqCst)).map(figure_block));
        Ok(CleanedDocument { title: Some("Fake Book".into()), page_count: 3, pages: Vec::new(), outline: Vec::new(), blocks, ..CleanedDocument::default() })
    }
}

pub(crate) struct FixedClock(Mutex<Timestamp>);

impl FixedClock {
    pub fn set(&self, now: Timestamp) {
        *self.0.lock().unwrap() = now;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

struct Stored {
    document: Document,
    pdf: Vec<u8>,
    meta: DocumentMeta,
    removed_at: Option<Timestamp>,
    is_counted: bool,
}

impl Stored {
    fn summary(&self) -> DocumentSummary {
        let summary = summarize(&self.document, &self.meta);
        DocumentSummary { reading: summary.reading.clone().filter(|_| self.is_counted), ..summary }
    }
}

#[derive(Default)]
pub(crate) struct InMemoryStore {
    documents: Mutex<HashMap<DocumentId, Stored>>,
    images: Mutex<HashMap<(DocumentId, ImageId), Vec<u8>>>,
    pending: Mutex<HashMap<DocumentId, PendingFigures>>,
    fails_next_save: AtomicBool,
    unchangeable: Mutex<Option<DocumentId>>,
    damaged: Mutex<Option<DocumentId>>,
    /// How often a book was read with its text.
    pub texts_read: AtomicUsize,
    hook: Hook,
}

impl InMemoryStore {
    /// From now on the bookkeeping of this book can't be read: it isn't listed, and asking for it is an error.
    pub fn damage(&self, id: &DocumentId) {
        *self.damaged.lock().unwrap() = Some(id.clone());
    }

    fn is_damaged(&self, id: &DocumentId) -> bool {
        self.damaged.lock().unwrap().as_ref() == Some(id)
    }

    fn check_readable(&self, id: &DocumentId) -> AppResult<()> {
        if self.is_damaged(id) { Err(AppError::new(ErrorName::DocumentDamaged)) } else { Ok(()) }
    }

    fn check_changeable(&self, id: &DocumentId) -> AppResult<()> {
        if self.unchangeable.lock().unwrap().as_ref() == Some(id) { Err(AppError::new(ErrorName::StorageFull).and(ErrorName::StorageFailed)) } else { Ok(()) }
    }

    pub fn fail_next_save(&self) {
        self.fails_next_save.store(true, Ordering::SeqCst);
    }

    /// From now on nothing about this book can be saved.
    pub fn refuse_changes_of(&self, id: &DocumentId) {
        *self.unchangeable.lock().unwrap() = Some(id.clone());
    }

    pub fn damage_pdf(&self, id: &DocumentId) {
        self.documents.lock().unwrap().get_mut(id).unwrap().pdf.truncate(9);
    }

    pub fn image_count(&self) -> usize {
        self.images.lock().unwrap().len()
    }

    pub fn original_pdf(&self, id: &DocumentId) -> Option<Vec<u8>> {
        self.documents.lock().unwrap().get(id).map(|stored| stored.pdf.clone())
    }

    /// As it is stored, under the PDF's own title; removed documents too (the reader hides them).
    pub fn document(&self, id: &DocumentId) -> Option<Document> {
        self.documents.lock().unwrap().get(id).map(|stored| stored.document.clone())
    }

    pub fn summary(&self, id: &DocumentId) -> Option<DocumentSummary> {
        self.documents.lock().unwrap().get(id).map(Stored::summary)
    }

    /// As if an older version had saved it.
    pub fn forget_length(&self, id: &DocumentId) {
        self.documents.lock().unwrap().get_mut(id).unwrap().is_counted = false;
    }

    pub fn contains(&self, id: &DocumentId) -> bool {
        self.documents.lock().unwrap().contains_key(id)
    }

    fn put(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta, moved: &dyn Fn(SentenceId) -> Option<SentenceId>) -> AppResult<()> {
        self.check_changeable(&document.id)?;
        if self.fails_next_save.swap(false, Ordering::SeqCst) {
            return Err(AppError::new(ErrorName::StorageFull));
        }
        let mut documents = self.documents.lock().unwrap();
        let (meta, removed_at) = match documents.get(&document.id) {
            Some(saved) => (meta.clone().merged_with_moved(&saved.meta, document.sentence_count(), moved), saved.removed_at),
            None => (meta.clone(), None),
        };
        documents.insert(document.id.clone(), Stored { document: document.clone(), pdf: original_pdf.to_vec(), meta, removed_at, is_counted: true });
        Ok(())
    }

    fn listed<T>(&self, id: &DocumentId, read: impl FnOnce(&Stored) -> T) -> Option<T> {
        self.documents.lock().unwrap().get(id).filter(|stored| stored.removed_at.is_none()).map(read)
    }

    pub fn set_position(&self, id: &DocumentId, sentence_id: u32) {
        self.save_place(id, sentence_id, None);
    }

    pub fn save_place(&self, id: &DocumentId, sentence_id: u32, listened_at: Option<Timestamp>) {
        self.change_meta(id, |meta| (meta.last_sentence_id, meta.listened_at) = (Some(SentenceId(sentence_id)), listened_at)).unwrap();
    }

    fn change_meta(&self, id: &DocumentId, change: impl FnOnce(&mut DocumentMeta)) -> AppResult<()> {
        let mut documents = self.documents.lock().unwrap();
        let stored = documents.get_mut(id).ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        change(&mut stored.meta);
        Ok(())
    }
}

impl DocumentReader for InMemoryStore {
    fn find(&self, id: &DocumentId) -> AppResult<Option<Document>> {
        self.texts_read.fetch_add(1, Ordering::SeqCst);
        let found = self.listed(id, |stored| Document { title: stored.meta.shown_title(&stored.document.title).to_string(), ..stored.document.clone() });
        self.hook.reach(Step::Read);
        Ok(found)
    }

    fn find_summary(&self, id: &DocumentId) -> AppResult<Option<DocumentSummary>> {
        self.check_readable(id)?;
        let found = self.listed(id, Stored::summary);
        self.hook.reach(Step::Read);
        Ok(found)
    }

    fn find_meta(&self, id: &DocumentId) -> AppResult<Option<DocumentMeta>> {
        self.check_readable(id)?;
        Ok(self.listed(id, |stored| stored.meta.clone()))
    }

    fn find_original_pdf(&self, id: &DocumentId) -> AppResult<Option<Vec<u8>>> {
        Ok(self.original_pdf(id))
    }

    fn find_image(&self, id: &DocumentId, image: &ImageId) -> AppResult<Option<Vec<u8>>> {
        Ok(self.images.lock().unwrap().get(&(id.clone(), image.clone())).cloned())
    }

    fn find_pending_figures(&self, id: &DocumentId) -> AppResult<Option<PendingFigures>> {
        Ok(self.pending.lock().unwrap().get(id).cloned())
    }

    fn list_named(&self, options: ListOptions, is_meant: &dyn Fn(&str, &str) -> bool) -> AppResult<Page<DocumentSummary>> {
        let limit = options.limit_or_default();
        let offset = options.offset.unwrap_or(0);
        let documents = self.documents.lock().unwrap();
        let mut items: Vec<DocumentSummary> = documents
            .iter()
            .filter(|(id, stored)| stored.removed_at.is_none() && !self.is_damaged(id))
            .map(|(_, stored)| stored.summary())
            .filter(|summary| is_meant(&summary.title, &summary.source_file_name))
            .collect();
        items.sort_by_key(|item| std::cmp::Reverse(item.last_opened_at));
        let total = items.len();
        Ok(Page { items: items.into_iter().skip(offset).take(limit).collect(), total, limit, offset })
    }

    fn find_damaged(&self, id: &DocumentId, _now: Timestamp) -> AppResult<Option<DamagedDocument>> {
        let documents = self.documents.lock().unwrap();
        let stored = documents.get(id).filter(|_| self.is_damaged(id));
        Ok(stored.map(|stored| DamagedDocument { meta: stored.meta.clone(), document: Some(stored.document.clone()) }))
    }

    fn list_damaged(&self) -> AppResult<Vec<DamagedBook>> {
        let damaged = self.damaged.lock().unwrap();
        Ok(damaged.iter().map(|id| DamagedBook { id: id.clone(), title: None, source_file_name: None }).collect())
    }

    fn list_removed(&self) -> AppResult<Vec<DocumentId>> {
        Ok(self.documents.lock().unwrap().iter().filter(|(_, stored)| stored.removed_at.is_some()).map(|(id, _)| id.clone()).collect())
    }

    /// The PDF's size stands in for the folder.
    fn library_usage(&self) -> AppResult<Vec<DocumentBytes>> {
        let documents = self.documents.lock().unwrap();
        let listed = documents.iter().filter(|(_, stored)| stored.removed_at.is_none());
        Ok(listed.map(|(id, stored)| DocumentBytes { document_id: id.clone(), bytes: stored.pdf.len() as u64 }).collect())
    }
}

impl DocumentWriter for InMemoryStore {
    fn save(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta) -> AppResult<()> {
        self.hook.reach(Step::Saving);
        self.put(document, original_pdf, meta, &Some)?;
        self.damaged.lock().unwrap().take_if(|damaged| *damaged == document.id);
        self.hook.reach(Step::Saved);
        Ok(())
    }

    fn mend_original_pdf(&self, id: &DocumentId, original_pdf: &[u8]) -> AppResult<bool> {
        let mut documents = self.documents.lock().unwrap();
        let stored = documents.get_mut(id).ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        let is_damaged = stored.pdf != original_pdf;
        stored.pdf = original_pdf.to_vec();
        Ok(is_damaged)
    }

    fn save_image(&self, id: &DocumentId, image: &EncodedImage) -> AppResult<()> {
        self.images.lock().unwrap().insert((id.clone(), image.id.clone()), image.bytes.clone());
        Ok(())
    }

    fn save_pending_figures(&self, id: &DocumentId, pending: Option<&PendingFigures>) -> AppResult<()> {
        let mut saved = self.pending.lock().unwrap();
        match pending {
            Some(pending) => saved.insert(id.clone(), pending.clone()),
            None => saved.remove(id),
        };
        Ok(())
    }

    fn add_images(&self, id: &DocumentId, cleaner_version: u32, images: &[(BlockId, FigureImage)], pending: Option<&PendingFigures>) -> AppResult<()> {
        let mut documents = self.documents.lock().unwrap();
        let Some(stored) = documents.get_mut(id).filter(|stored| stored.document.cleaner_version == cleaner_version) else {
            return Ok(());
        };
        stored.document.set_images(images);
        self.save_pending_figures(id, pending)
    }

    fn replace(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta, moved: &dyn Fn(SentenceId) -> Option<SentenceId>) -> AppResult<()> {
        if !self.contains(&document.id) {
            return Err(AppError::new(ErrorName::DocumentNotFound));
        }
        self.put(document, original_pdf, meta, moved)?;
        Ok(())
    }

    fn save_length(&self, id: &DocumentId, length: &BookLength) -> AppResult<()> {
        let mut documents = self.documents.lock().unwrap();
        let stored = documents.get_mut(id).filter(|stored| *length == BookLength::of(&stored.document));
        stored.into_iter().for_each(|stored| stored.is_counted = true);
        Ok(())
    }

    fn set_custom_title(&self, id: &DocumentId, title: Option<&str>) -> AppResult<()> {
        self.change_meta(id, |meta| meta.custom_title = title.map(String::from))
    }

    fn update_meta(&self, id: &DocumentId, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<()> {
        let mut documents = self.documents.lock().unwrap();
        let stored = documents.get_mut(id).ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        let mut meta = stored.meta.clone();
        change(&mut meta)?;
        self.check_changeable(id)?;
        stored.meta = meta;
        Ok(())
    }

    fn update_meta_of(&self, id: &DocumentId, cleaner_version: u32, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<bool> {
        self.hook.reach(Step::Updating);
        if self.document(id).is_none_or(|document| document.cleaner_version != cleaner_version) {
            return Ok(false);
        }
        self.update_meta(id, change).map(|()| true)
    }

    fn mark_opened(&self, id: &DocumentId, opened_at: Timestamp) -> AppResult<()> {
        self.check_changeable(id)?;
        self.change_meta(id, |meta| meta.last_opened_at = opened_at)
    }

    fn set_removed(&self, id: &DocumentId, removed_at: Option<Timestamp>) -> AppResult<()> {
        let mut documents = self.documents.lock().unwrap();
        let stored = documents.get_mut(id).ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        stored.removed_at = removed_at;
        Ok(())
    }

    fn delete_unused_images(&self, document: &Document) -> AppResult<()> {
        let is_used = |image: &ImageId| document.blocks.iter().filter_map(|block| block.image.as_ref()).any(|used| used.id == *image);
        self.images.lock().unwrap().retain(|(owner, image), _| *owner != document.id || is_used(image));
        Ok(())
    }

    fn delete_unfinished(&self, _unchanged_for: Duration) -> AppResult<usize> {
        Ok(0)
    }

    fn delete(&self, id: &DocumentId) -> AppResult<()> {
        self.documents.lock().unwrap().remove(id);
        self.images.lock().unwrap().retain(|(owner, _), _| owner != id);
        self.pending.lock().unwrap().remove(id);
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct MemoryWaiting(Mutex<Vec<BackupBook>>);

impl WaitingPlaces for MemoryWaiting {
    fn all(&self) -> AppResult<Vec<BackupBook>> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn update(&self, change: &mut dyn FnMut(&mut Vec<BackupBook>)) -> AppResult<()> {
        change(&mut self.0.lock().unwrap());
        Ok(())
    }

    fn forget_all(&self) -> AppResult<usize> {
        Ok(self.0.lock().unwrap().drain(..).count())
    }
}

/// All fakes wired together; the clock starts at `at(100)`.
pub(crate) struct Library {
    pub store: Arc<InMemoryStore>,
    pub source: Arc<FakeSource>,
    pub cleaner: Arc<FakeCleaner>,
    pub clock: Arc<FixedClock>,
    pub audio: Arc<MemoryCache>,
    pub hook: Hook,
    pub waiting: Arc<MemoryWaiting>,
    pub corrections: Arc<MemoryCorrections>,
    openings: Arc<Openings>,
}

impl Library {
    pub fn new(cleaner_version: u32) -> Self {
        let hook = Hook::default();
        Self {
            store: Arc::new(InMemoryStore { hook: hook.clone(), ..InMemoryStore::default() }),
            source: Arc::new(FakeSource { hook: hook.clone(), ..FakeSource::default() }),
            cleaner: Arc::new(FakeCleaner::new(cleaner_version, hook.clone())),
            clock: Arc::new(FixedClock(Mutex::new(at(100)))),
            audio: Arc::default(),
            hook,
            waiting: Arc::default(),
            corrections: Arc::default(),
            openings: Arc::default(),
        }
    }

    pub fn pipeline(&self) -> Arc<DocumentPipeline> {
        Arc::new(DocumentPipeline::new(self.source.clone(), self.source.clone(), self.cleaner.clone(), Arc::new(HookedSplitter(self.hook.clone()))))
    }

    pub fn reader(&self) -> Arc<dyn DocumentReader> {
        self.store.clone()
    }

    pub fn retention(&self) -> Arc<dyn AudioRetention> {
        self.audio.clone()
    }

    pub fn writer(&self) -> Arc<dyn DocumentWriter> {
        self.store.clone()
    }

    pub fn openings(&self) -> Arc<Openings> {
        self.openings.clone()
    }

    pub fn deps(&self) -> DocumentDeps {
        DocumentDeps {
            pipeline: self.pipeline(),
            reader: self.reader(),
            writer: self.writer(),
            retention: self.retention(),
            clock: self.clock(),
            openings: self.openings(),
        }
    }

    pub fn jobs(&self) -> Arc<ExportJobs> {
        let deps = ExportDeps {
            speech: None,
            reader: self.reader(),
            cache: self.audio.clone(),
            decoder: Arc::new(CountingDecoder),
            exporter: Arc::new(FakeExporter::default()),
            store: Arc::new(MemoryRecordStore::default()),
            clock: self.clock(),
            time_stretch: None,
        };
        Arc::new(ExportJobs::start(deps, ExportSettings::default()).unwrap())
    }

    pub fn restored_places(&self) -> Arc<RestoredPlaces> {
        self.restored_places_with(&self.jobs())
    }

    pub fn restored_places_with(&self, jobs: &Arc<ExportJobs>) -> Arc<RestoredPlaces> {
        Arc::new(RestoredPlaces::new(self.reader(), self.writer(), self.waiting.clone(), jobs))
    }

    pub fn clock(&self) -> Arc<dyn Clock> {
        self.clock.clone()
    }

    /// Imports `PDF_BYTES` through the real pipeline and returns its id.
    pub fn add_book(&self) -> DocumentId {
        let id = id_for(1);
        let processed = self.pipeline().process(&id, "Book.pdf", PDF_BYTES, &Cancellation::default(), &mut |image| self.store.save_image(&id, image));
        let ProcessedPdf { document, pending } = processed.unwrap();
        self.store.save_pending_figures(&id, pending.as_ref()).unwrap();
        let now = self.clock.now();
        self.store.save(&document, PDF_BYTES, &DocumentMeta::added(now)).unwrap();
        id
    }
}
