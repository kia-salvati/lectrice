use std::sync::Arc;
use std::time::{Duration, Instant};

use lectrice_domain::{
    AppError, AppResult, AudioRetention, BlockKind, BookLength, Cancellation, Deadline, Document, DocumentCleaner, DocumentId, DocumentMeta, DocumentReader,
    DocumentSummary, DocumentWriter, EncodedImage, ErrorName, FailedUpdate, FigureImage, FigureRegion, PdfFigureSource, PdfTextSource, PendingFigure,
    PendingFigures, PlaceFinder, SentenceSplitter, WorkLimits,
};
use tracing::{info, warn};

use super::build::{DocumentOrigin, build_document};
use super::relocate::relocate;

const NAME: &str = "DocumentPipeline";
/// Cleaning and drawing one PDF together, with time for a slow phone. Reading it has the reader's own limit, and waiting for another PDF
/// takes time from neither.
const MAX_WORK_TIME: Duration = Duration::from_secs(300);
/// How often one cleaner is tried on a saved book whose PDF it can't get through.
const MAX_UPDATE_TRIES: u32 = 3;

/// PDF bytes → text runs → cleaned blocks → numbered sentences and rendered figures. Saves nothing but the figures.
pub struct DocumentPipeline {
    source: Arc<dyn PdfTextSource>,
    figures: Arc<dyn PdfFigureSource>,
    cleaner: Arc<dyn DocumentCleaner>,
    splitter: Arc<dyn SentenceSplitter>,
    max_work_time: Duration,
}

pub struct ProcessedPdf {
    pub document: Document,
    /// The figures the document has no image for yet, to be saved beside it.
    pub pending: Option<PendingFigures>,
}

impl DocumentPipeline {
    pub fn new(
        source: Arc<dyn PdfTextSource>,
        figures: Arc<dyn PdfFigureSource>,
        cleaner: Arc<dyn DocumentCleaner>,
        splitter: Arc<dyn SentenceSplitter>,
    ) -> Self {
        Self { source, figures, cleaner, splitter, max_work_time: MAX_WORK_TIME }
    }

    #[cfg(test)]
    pub(crate) fn with_max_work_time(self, max_work_time: Duration) -> Self {
        Self { max_work_time, ..self }
    }

    /// Saved with an older cleaner, so it should be re-cleaned from its original PDF.
    pub fn is_outdated(&self, document: &Document) -> bool {
        document.cleaner_version < self.cleaner.version()
    }

    /// The version that a document cleaned now would have.
    pub fn cleaner_version(&self) -> u32 {
        self.cleaner.version()
    }

    /// Whether opening a book that was cleaned by `cleaner_version` cleans it again first: with a newer cleaner that didn't fail on its PDF.
    pub(crate) fn updates_when_opened(&self, reader: &dyn DocumentReader, id: &DocumentId, cleaner_version: u32) -> AppResult<bool> {
        let current = self.cleaner.version();
        if cleaner_version >= current {
            return Ok(false);
        }
        let failed = reader.find_meta(id)?.and_then(|meta| meta.failed_update);
        Ok(!failed.is_some_and(|failed| failed.cleaner_version == current && failed.tries >= MAX_UPDATE_TRIES))
    }

    /// `store_image` gets each figure as soon as it is rendered. After `cancellation` it ends soon, with
    /// `RequestCancelled`; what `store_image` got by then is the caller's to delete.
    pub fn process(
        &self,
        id: &DocumentId,
        source_file_name: &str,
        pdf: &[u8],
        cancellation: &Cancellation,
        store_image: &mut dyn FnMut(&EncodedImage) -> AppResult<()>,
    ) -> AppResult<ProcessedPdf> {
        let started = Instant::now();
        let content = self.source.read_runs(pdf, cancellation)?;
        info!(service = NAME, doc_id = %id, pages = content.pages.len(), runs = content.runs.len(), "pdf text read");

        let work_started = Instant::now();
        let deadline = Deadline::after(self.max_work_time);
        let cleaned = self.cleaner.clean(content, &deadline, cancellation)?;
        info!(service = NAME, doc_id = %id, blocks = cleaned.blocks.len(), removed_lines = cleaned.removed.len(), "document cleaned");
        let regions: Vec<FigureRegion> = cleaned.blocks.iter().filter_map(|block| block.figure).collect();

        let origin = DocumentOrigin { id, source_file_name, cleaner_version: self.cleaner.version() };
        let mut document = build_document(origin, cleaned, self.splitter.as_ref(), &WorkLimits { deadline: &deadline, cancellation })?;
        let time_left = self.max_work_time.saturating_sub(work_started.elapsed());
        let pending = self.add_images(&mut document, pdf, &regions, time_left, cancellation, store_image)?;
        let duration_ms = started.elapsed().as_millis();
        info!(service = NAME, doc_id = %id, blocks = document.blocks.len(), sentences = document.sentence_count(), toc_entries = document.toc.len(), duration_ms, "sentences split");
        Ok(ProcessedPdf { document, pending })
    }

    /// Renders the figures and gives each figure block its image. Figure blocks and `regions` are in the same order. `time_left` counts from
    /// this PDF's turn with the reader. Returns the figures that are still to be drawn.
    fn add_images(
        &self,
        document: &mut Document,
        pdf: &[u8],
        regions: &[FigureRegion],
        time_left: Duration,
        cancellation: &Cancellation,
        store_image: &mut dyn FnMut(&EncodedImage) -> AppResult<()>,
    ) -> AppResult<Option<PendingFigures>> {
        let started = Instant::now();
        let mut images: Vec<Option<FigureImage>> = vec![None; regions.len()];
        let mut drawn_bytes = 0;
        let left = self.draw(pdf, regions, &mut || Ok(Deadline::after(time_left)), cancellation, &mut |index, file, image| {
            store_image(file)?;
            drawn_bytes += file.bytes.len() as u64;
            images[index] = Some(image);
            Ok(())
        })?;
        let rendered = images.iter().flatten().count();
        let mut figure_blocks: Vec<_> = document.blocks.iter_mut().filter(|block| block.kind == BlockKind::Figure).collect();
        let figures: Vec<_> = left.iter().map(|&index| PendingFigure { block: figure_blocks[index].id, region: regions[index] }).collect();
        figure_blocks.iter_mut().zip(images).for_each(|(block, image)| block.image = image);
        let duration_ms = started.elapsed().as_millis();
        info!(service = NAME, doc_id = %document.id, figures = regions.len(), rendered, left = left.len(), bytes = drawn_bytes, duration_ms, "figures rendered");
        Ok((!figures.is_empty()).then_some(PendingFigures { cleaner_version: document.cleaner_version, redraws: 0, drawn_bytes, figures }))
    }

    /// Renders the regions and hands each file to `store` with its place in `regions` and what the document says about it.
    /// `start`, and the places another try may still draw: as in [`PdfFigureSource::render_figures`].
    pub(crate) fn draw(
        &self,
        pdf: &[u8],
        regions: &[FigureRegion],
        start: &mut dyn FnMut() -> AppResult<Deadline>,
        cancellation: &Cancellation,
        store: &mut dyn FnMut(usize, &EncodedImage, FigureImage) -> AppResult<()>,
    ) -> AppResult<Vec<usize>> {
        self.figures.render_figures(pdf, regions, start, cancellation, &mut |index, file| {
            let image = FigureImage { id: file.id.clone(), width: file.width, height: file.height, column_share: regions[index].column_share };
            store(index, &file, image)
        })
    }

    /// Re-cleans `stale` from its original PDF and saves it with `meta`. The reading position and the bookmarks move along with
    /// their sentences. Its cached audio goes: clips are keyed by the cleaner version, so nothing would ever play them again.
    /// Cancelled or failed before the new text is saved, everything stays as it was; from then on it runs to its end.
    ///
    /// `None` when it failed: the book could be read before, so it opens as it was saved. What comes from the PDF is remembered
    /// ([`Self::updates_when_opened`]); after anything else the next opening tries again. Only a caller that gave up gets an error.
    pub(crate) fn reclean(
        &self,
        writer: &dyn DocumentWriter,
        retention: &dyn AudioRetention,
        stale: &Document,
        pdf: &[u8],
        meta: DocumentMeta,
        cancellation: &Cancellation,
    ) -> AppResult<Option<(Document, DocumentMeta)>> {
        match self.reclean_and_save(writer, retention, stale, pdf, meta, cancellation) {
            Err(error) if !error.is(ErrorName::RequestCancelled) => {
                warn!(service = NAME, doc_id = %stale.id, version = stale.cleaner_version, error = %error, "the update failed, the book opens as it was saved");
                self.remember_failure(writer, stale, &error);
                Ok(None)
            }
            updated => updated.map(Some),
        }
    }

    fn remember_failure(&self, writer: &dyn DocumentWriter, stale: &Document, error: &AppError) {
        let used = tries_used_up_by(error);
        if used == 0 {
            return;
        }
        let cleaner_version = self.cleaner.version();
        let remembered = writer.update_meta_of(&stale.id, stale.cleaner_version, &mut |meta| {
            let before = meta.failed_update.filter(|failed| failed.cleaner_version == cleaner_version).map_or(0, |failed| failed.tries);
            meta.failed_update = Some(FailedUpdate { cleaner_version, tries: before.saturating_add(used) });
            Ok(())
        });
        match remembered {
            Ok(_) => info!(service = NAME, doc_id = %stale.id, cleaner_version, used, "failed update saved"),
            Err(error) => warn!(service = NAME, doc_id = %stale.id, error = %error, "the failed update can't be remembered"),
        }
    }

    fn reclean_and_save(
        &self,
        writer: &dyn DocumentWriter,
        retention: &dyn AudioRetention,
        stale: &Document,
        pdf: &[u8],
        meta: DocumentMeta,
        cancellation: &Cancellation,
    ) -> AppResult<(Document, DocumentMeta)> {
        let processed = self
            .process(&stale.id, &stale.source_file_name, pdf, cancellation, &mut |image| writer.save_image(&stale.id, image))
            .and_then(|processed| cancellation.check().map(|()| processed));
        let ProcessedPdf { document, pending } = processed.inspect_err(|error| {
            info!(service = NAME, doc_id = %stale.id, reason = error.primary().as_str(), "the update didn't finish, the saved document stays");
            if let Err(error) = writer.delete_unused_images(stale) {
                warn!(service = NAME, doc_id = %stale.id, error = %error, "the pictures of the unfinished update are left behind");
            }
        })?;
        let (old_places, places) = (PlaceFinder::new(stale), PlaceFinder::new(&document));
        let moved = |id| relocate(&old_places, &places, id);
        let last_sentence_id = meta.last_sentence_id.and_then(moved);
        let listened_at = meta.listened_at.filter(|_| last_sentence_id.is_some());
        let meta = DocumentMeta { last_sentence_id, listened_at, ..meta };

        writer.save_pending_figures(&document.id, pending.as_ref())?;
        writer.replace(&document, pdf, &meta, &moved)?;
        info!(service = NAME, doc_id = %document.id, from_version = stale.cleaner_version, to_version = document.cleaner_version, "document re-cleaned and saved");
        // The book is saved and opens either way; what stays behind goes with the size cap.
        match retention.unpin(&stale.id).and_then(|()| retention.remove_document(&stale.id)) {
            Ok(eviction) => {
                info!(service = NAME, doc_id = %stale.id, clips = eviction.evicted_clips(), freed_bytes = eviction.freed_bytes, "audio of the old text deleted")
            }
            Err(error) => warn!(service = NAME, doc_id = %stale.id, error = %error, "the audio of the old text is left behind"),
        }
        Ok((document, meta))
    }
}

/// What a PDF says of itself won't change. A reader that died on it may have had another reason once, but not again and again. Too
/// little memory or a disk that fails say nothing about the PDF.
fn tries_used_up_by(error: &AppError) -> u32 {
    match error.primary() {
        ErrorName::PdfInvalid | ErrorName::PdfEncrypted | ErrorName::PdfNoText | ErrorName::PdfTooComplex => MAX_UPDATE_TRIES,
        ErrorName::PdfReadFailed => 1,
        _ => 0,
    }
}

/// `document` as the pipeline makes it, with the PDF's own title.
pub(crate) fn summarize(document: &Document, meta: &DocumentMeta) -> DocumentSummary {
    DocumentSummary {
        id: document.id.clone(),
        title: meta.shown_title(&document.title).to_string(),
        pdf_title: document.title.clone(),
        source_file_name: document.source_file_name.clone(),
        page_count: document.page_count,
        sentence_count: document.sentence_count(),
        cleaner_version: document.cleaner_version,
        added_at: meta.added_at,
        last_opened_at: meta.last_opened_at,
        last_sentence_id: meta.last_sentence_id,
        listened_at: meta.listened_at,
        reading: Some(BookLength::of(document).progress_at(meta.last_sentence_id)),
    }
}

pub(crate) fn meta_of(summary: &DocumentSummary) -> DocumentMeta {
    DocumentMeta {
        added_at: summary.added_at,
        last_opened_at: summary.last_opened_at,
        last_sentence_id: summary.last_sentence_id,
        listened_at: summary.listened_at,
        // The summary has none; the saved ones are merged in when the document is saved again.
        bookmarks: Vec::new(),
        failed_update: None,
        custom_title: (summary.title != summary.pdf_title).then(|| summary.title.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::fakes::{Library, PDF_BYTES, Step, id_for};

    const WORK_TIME: Duration = Duration::from_millis(200);

    /// Adds a book with two figures; the step takes longer than all the work may.
    fn process_with_slow(slow: Step) -> AppResult<ProcessedPdf> {
        let library = Library::new(1);
        library.cleaner.set_figures(2);
        library.hook.set(move |step| {
            if step == slow {
                std::thread::sleep(WORK_TIME * 2);
            }
        });
        let pipeline = Arc::into_inner(library.pipeline()).unwrap().with_max_work_time(WORK_TIME);
        pipeline.process(&id_for(1), "Book.pdf", PDF_BYTES, &Cancellation::default(), &mut |_| Ok(()))
    }

    /// Another PDF can hold the reader for minutes, before the text is read and again before the figures are drawn.
    #[test]
    fn waiting_for_the_reader_takes_no_time_from_the_import() {
        for waits in [Step::Reading, Step::Waiting] {
            assert!(process_with_slow(waits).unwrap().pending.is_none(), "{waits:?}: every figure is drawn");
        }
    }

    #[test]
    fn work_that_takes_too_long_ends_the_import() {
        for works in [Step::Cleaning, Step::Splitting] {
            assert_eq!(process_with_slow(works).err().map(|error| error.primary()), Some(ErrorName::PdfTooComplex), "{works:?}");
        }
    }
}
