use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lectrice_domain::{AppError, AppResult, Cancellation, Deadline, Document, DocumentId, DocumentReader, DocumentWriter, ErrorName, PendingFigures};
use tracing::{info, warn};

use super::pipeline::DocumentPipeline;

const NAME: &str = "FigureRedraw";
const THREAD_NAME: &str = "figure-redraw";
/// How many times a book's missing figures are tried again after its import, at most once each time it is opened. A PDF
/// that always ends its reader must not be tried forever.
const MAX_REDRAWS: u32 = 3;
/// A PDF that is imported meanwhile waits for the reader this long at most.
const REDRAW_TIME: Duration = Duration::from_secs(60);
/// What the pictures of one book may take, as at the import: tries together must not fill the disk.
const MAX_DRAWN_BYTES: u64 = 300 * 1024 * 1024;

/// Draws the figures an import had to leave out, in the background: the book opens at once, and shows them the next time.
pub(crate) struct FigureRedraw {
    pipeline: Arc<DocumentPipeline>,
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
    /// One book at a time; another one waits until it is opened again.
    is_running: AtomicBool,
}

impl FigureRedraw {
    pub fn new(pipeline: Arc<DocumentPipeline>, reader: Arc<dyn DocumentReader>, writer: Arc<dyn DocumentWriter>) -> Arc<Self> {
        Arc::new(Self { pipeline, reader, writer, is_running: AtomicBool::new(false) })
    }

    /// Never fails: the book opens either way.
    pub fn start_if_pending(self: &Arc<Self>, document: &Document) {
        if self.is_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let id = document.id.clone();
        let pending = self.reader.find_pending_figures(&id).unwrap_or_else(|error| {
            warn!(service = NAME, doc_id = %id, error = %error, "cannot tell which figures are missing");
            None
        });
        let Some(pending) = pending.filter(|pending| pending.cleaner_version == document.cleaner_version && may_be_tried(pending)) else {
            self.is_running.store(false, Ordering::SeqCst);
            return;
        };
        let this = self.clone();
        let started = std::thread::Builder::new().name(THREAD_NAME.to_string()).spawn(move || {
            if let Err(error) = this.run(&id, pending) {
                warn!(service = NAME, doc_id = %id, error = %error, "drawing the missing figures ended early");
            }
            this.is_running.store(false, Ordering::SeqCst);
        });
        if let Err(error) = started {
            warn!(service = NAME, doc_id = %document.id, error = %error, "cannot start the thread for the missing figures");
            self.is_running.store(false, Ordering::SeqCst);
        }
    }

    fn run(&self, id: &DocumentId, mut pending: PendingFigures) -> AppResult<()> {
        let pdf = self.reader.find_original_pdf(id)?;
        info!(service = NAME, doc_id = %id, found = pdf.is_some(), figures = pending.figures.len(), redraws = pending.redraws, "drawing missing figures");
        let Some(pdf) = pdf else { return Ok(()) };

        // Counted before the work: a PDF that takes the whole app down must run out of tries, too. But only once the reader is
        // free: waiting for other PDFs is no try and takes none of its time.
        let counted = PendingFigures { redraws: pending.redraws + 1, ..pending.clone() };
        let mut has_started = false;
        let mut start = || {
            self.writer.add_images(id, counted.cleaner_version, &[], Some(&counted))?;
            has_started = true;
            Ok(Deadline::after(REDRAW_TIME))
        };
        let regions: Vec<_> = pending.figures.iter().map(|figure| figure.region).collect();
        let mut is_drawn = vec![false; regions.len()];
        let mut images = Vec::new();
        let drawing = self.pipeline.draw(&pdf, &regions, &mut start, &Cancellation::default(), &mut |index, file, image| {
            if pending.drawn_bytes >= MAX_DRAWN_BYTES {
                return Err(AppError::new(ErrorName::PdfTooComplex).with_detail("the book's pictures are over their limit"));
            }
            // Its folder must not come back once the book is deleted.
            if self.reader.find_summary(id)?.is_none() {
                return Err(AppError::new(ErrorName::DocumentNotFound).with_detail("removed while its figures were drawn"));
            }
            self.writer.save_image(id, file)?;
            pending.drawn_bytes += file.bytes.len() as u64;
            is_drawn[index] = true;
            images.push((pending.figures[index].block, image));
            Ok(())
        });
        let (left, error) = match drawing {
            Ok(left) => (left, None),
            Err(error) => ((0..regions.len()).filter(|&index| !is_drawn[index]).collect(), Some(error)),
        };
        if has_started {
            pending.redraws = counted.redraws;
        }
        pending.figures = left.into_iter().map(|index| pending.figures[index]).collect();
        self.writer.add_images(id, pending.cleaner_version, &images, Some(&pending).filter(|pending| may_be_tried(pending)))?;
        info!(service = NAME, doc_id = %id, drawn = images.len(), left = pending.figures.len(), "missing figures drawn");
        error.map_or(Ok(()), Err)
    }
}

fn may_be_tried(pending: &PendingFigures) -> bool {
    !pending.figures.is_empty() && pending.redraws < MAX_REDRAWS && pending.drawn_bytes < MAX_DRAWN_BYTES
}

#[cfg(test)]
mod tests {
    use lectrice_domain::BlockKind;

    use super::*;
    use crate::documents::fakes::{Library, Step, at};

    /// A book with figures on pages 1 to 4, imported while those on `undrawable` ended the reader.
    fn imported(undrawable: &[u32]) -> (Library, DocumentId, Arc<FigureRedraw>) {
        let library = Library::new(1);
        library.cleaner.set_figures(4);
        library.source.set_undrawable(undrawable);
        let id = library.add_book();
        let redraw = FigureRedraw::new(library.pipeline(), library.reader(), library.writer());
        (library, id, redraw)
    }

    /// Opens the book as `GetDocument` does and waits for the drawing.
    fn open(library: &Library, redraw: &Arc<FigureRedraw>, id: &DocumentId) {
        redraw.start_if_pending(&library.store.document(id).unwrap());
        while redraw.is_running.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Which of the four figures have an image, by the page it shows.
    fn shown(library: &Library, id: &DocumentId) -> Vec<Option<u32>> {
        let blocks = library.store.document(id).unwrap().blocks;
        blocks.iter().filter(|block| block.kind == BlockKind::Figure).map(|block| block.image.as_ref().map(|image| image.width)).collect()
    }

    #[test]
    fn figures_an_import_lost_are_drawn_when_the_book_is_opened() {
        let (library, id, redraw) = imported(&[2, 4]);
        assert_eq!(shown(&library, &id), [Some(1), None, Some(3), None]);
        library.source.set_undrawable(&[]);

        open(&library, &redraw, &id);

        assert_eq!(shown(&library, &id), [Some(1), Some(2), Some(3), Some(4)]);
        assert_eq!((library.store.image_count(), library.source.drawings()), (4, 2));
        assert_eq!(library.store.find_pending_figures(&id).unwrap(), None);
        open(&library, &redraw, &id);
        assert_eq!(library.source.drawings(), 2, "nothing is left to draw");
    }

    #[test]
    fn a_figure_that_always_ends_the_reader_is_given_up_after_some_openings() {
        let (library, id, redraw) = imported(&[2]);

        for _ in 0..10 {
            open(&library, &redraw, &id);
        }

        assert_eq!(library.source.drawings(), 1 + MAX_REDRAWS as usize);
        assert_eq!(shown(&library, &id), [Some(1), None, Some(3), Some(4)]);
    }

    /// The app itself ends while it draws (the reader in process): the try counts although its end was never saved.
    #[test]
    fn a_try_counts_from_its_start() {
        let (library, id, redraw) = imported(&[2]);
        let pending = library.store.find_pending_figures(&id).unwrap().unwrap();
        library.source.crash_while_drawing();

        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| redraw.run(&id, pending))).is_err());

        assert_eq!(library.store.find_pending_figures(&id).unwrap().unwrap().redraws, 1);
    }

    /// A long import holds the reader, and the app may end meanwhile: nothing was tried yet.
    #[test]
    fn waiting_for_the_reader_is_no_try() {
        let (library, id, redraw) = imported(&[2]);
        let counted: Arc<std::sync::Mutex<Vec<u32>>> = Arc::default();
        library.hook.set({
            let (counted, reader, id) = (counted.clone(), library.reader(), id.clone());
            move |step| {
                if step == Step::Waiting || step == Step::Drawing {
                    counted.lock().unwrap().push(reader.find_pending_figures(&id).unwrap().unwrap().redraws);
                }
            }
        });
        library.source.set_undrawable(&[]);

        open(&library, &redraw, &id);

        assert_eq!(*counted.lock().unwrap(), [0, 1], "while it waits, and while it draws");
    }

    #[test]
    fn a_book_removed_or_cleaned_again_meanwhile_is_left_alone() {
        let (library, id, redraw) = imported(&[2]);
        library.source.set_undrawable(&[]);
        let pending = library.store.find_pending_figures(&id).unwrap().unwrap();
        library.store.set_removed(&id, Some(at(150))).unwrap();
        assert_eq!(redraw.run(&id, pending.clone()).unwrap_err().primary(), ErrorName::DocumentNotFound);
        assert_eq!(library.store.image_count(), 3);

        library.store.set_removed(&id, None).unwrap();
        library.store.save_pending_figures(&id, Some(&PendingFigures { cleaner_version: 9, ..pending })).unwrap();
        open(&library, &redraw, &id);
        assert_eq!(shown(&library, &id), [Some(1), None, Some(3), Some(4)], "block ids of another cleaning say nothing");
    }

    #[test]
    fn the_pictures_of_all_tries_together_stay_within_the_limit() {
        let (library, id, redraw) = imported(&[2]);
        library.source.set_undrawable(&[]);
        let pending = library.store.find_pending_figures(&id).unwrap().unwrap();
        library.store.save_pending_figures(&id, Some(&PendingFigures { drawn_bytes: MAX_DRAWN_BYTES, ..pending })).unwrap();
        open(&library, &redraw, &id);
        assert_eq!(library.source.drawings(), 1);
    }
}
