use std::sync::Arc;

use lectrice_domain::{
    AppError, AppResult, Cancellation, ContentHasher, DamagedDocument, DocumentId, DocumentMeta, DocumentSummary, ErrorName, PlaceFinder, Timestamp,
};
use tracing::{info, warn};

use super::deps::DocumentDeps;
use super::openings::opens_without_room;
use super::pipeline::{ProcessedPdf, meta_of, summarize};
use super::relocate::relocate;
use super::waiting::RestoredPlaces;
use crate::{RequestContext, UseCase};

const PDF_MAGIC: &[u8] = b"%PDF-";
/// Readers accept the header anywhere in the first KiB (some files start with junk bytes).
const PDF_HEADER_SEARCH_BYTES: usize = 1024;
const FALLBACK_FILE_NAME: &str = "document.pdf";

#[derive(Debug, Clone)]
pub struct ImportPdfArgs {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPdf {
    pub summary: DocumentSummary,
    pub already_in_library: bool,
}

/// Adds a PDF to the library, or reopens it when the same bytes were imported before; a damaged book is made again. Cancelled or
/// failed, a new book leaves nothing behind, and one that was there stays as it was.
pub struct ImportPdf {
    hasher: Arc<dyn ContentHasher>,
    deps: DocumentDeps,
    restored: Arc<RestoredPlaces>,
    max_upload_bytes: usize,
}

impl ImportPdf {
    pub fn new(hasher: Arc<dyn ContentHasher>, deps: DocumentDeps, restored: Arc<RestoredPlaces>, max_upload_bytes: usize) -> Self {
        Self { hasher, deps, restored, max_upload_bytes }
    }

    /// A book that isn't in the library yet, with the place, bookmarks and name that waited for it. The caller has the document to
    /// itself ([`super::Openings`]), so what is deleted when this ends early is its own.
    fn add(&self, cancellation: &Cancellation, id: &DocumentId, file_name: &str, pdf: &[u8], now: Timestamp) -> AppResult<DocumentSummary> {
        // A listed book whose text is missing is made again; its folder isn't this import's to delete.
        let is_new = self.deps.reader.find_summary(id)?.is_none();
        let waiting = if is_new { self.restored.find(id) } else { None };
        let saved = self.deps.pipeline.process(id, file_name, pdf, cancellation, &mut |image| self.deps.writer.save_image(id, image)).and_then(
            |ProcessedPdf { document, pending }| {
                cancellation.check()?;
                self.deps.writer.save_pending_figures(id, pending.as_ref())?;
                let mut meta = DocumentMeta::added(now);
                if let Some(book) = &waiting {
                    book.join_into(&mut meta, &PlaceFinder::new(&document), false);
                }
                self.deps.writer.save(&document, pdf, &meta)?;
                // Writing a large PDF takes a moment, too.
                cancellation.check().map(|()| (document, meta))
            },
        );
        let (document, meta) = saved.inspect_err(|_| {
            if is_new && let Err(error) = self.deps.writer.delete(id) {
                warn!(service = Self::NAME, doc_id = %id, error = %error, "the files of an unfinished import are left behind");
            }
        })?;
        if waiting.is_some() {
            self.restored.take_out(id);
        }
        Ok(summarize(&document, &meta))
    }

    /// Makes a book again that is here and damaged, with what can still be read of its place, bookmarks and name: adding its PDF once more
    /// asks for that. `None` when it isn't damaged. Cancelled or failed, it stays as it was.
    fn repair(&self, cancellation: &Cancellation, id: &DocumentId, file_name: &str, pdf: &[u8], now: Timestamp) -> AppResult<Option<DocumentSummary>> {
        let Some(DamagedDocument { meta: found, document: old }) = self.deps.reader.find_damaged(id, now)? else { return Ok(None) };
        info!(service = Self::NAME, doc_id = %id, has_text = old.is_some(), bookmarks = found.bookmarks.len(), has_place = found.last_sentence_id.is_some(), "repairing a damaged book");
        let processed = self.deps.pipeline.process(id, file_name, pdf, cancellation, &mut |image| self.deps.writer.save_image(id, image));
        let ProcessedPdf { document, pending } = processed.and_then(|processed| cancellation.check().map(|()| processed)).inspect_err(|_| {
            if let Some(old) = &old
                && let Err(error) = self.deps.writer.delete_unused_images(old)
            {
                warn!(service = Self::NAME, doc_id = %id, error = %error, "the pictures of an unfinished repair are left behind");
            }
        })?;
        let (old_places, places) = (old.as_ref().map(PlaceFinder::new), PlaceFinder::new(&document));
        // Without the old text the numbers are all there is.
        let moved = |sentence| old_places.as_ref().map_or(Some(sentence), |old| relocate(old, &places, sentence));
        let meta = DocumentMeta::added(now).merged_with_moved(&found, document.sentence_count(), &moved);
        self.deps.writer.save_pending_figures(id, pending.as_ref())?;
        self.deps.writer.save(&document, pdf, &meta)?;
        info!(service = Self::NAME, doc_id = %id, "damaged book repaired");
        Ok(Some(summarize(&document, &meta)))
    }

    fn import(&self, cancellation: &Cancellation, id: &DocumentId, file_name: &str, pdf: &[u8], now: Timestamp) -> AppResult<ImportedPdf> {
        let (summary, already_in_library) = match self.reopen(cancellation, id, pdf, now) {
            Ok(Some(summary)) => (summary, true),
            Ok(None) => (self.add(cancellation, id, file_name, pdf, now)?, false),
            Err(error) if error.is(ErrorName::DocumentDamaged) => (self.repair(cancellation, id, file_name, pdf, now)?.ok_or(error)?, false),
            Err(error) => return Err(error),
        };
        // What was restored while the book was removed, or before a repair.
        self.restored.join(id);
        let summary = self.deps.reader.find_summary(id)?.unwrap_or(summary);
        Ok(ImportedPdf { summary, already_in_library })
    }

    fn check_pdf(&self, bytes: &[u8]) -> AppResult<()> {
        if bytes.is_empty() {
            return Err(AppError::new(ErrorName::UploadMissingFile).with_detail("uploaded file is empty"));
        }
        if bytes.len() > self.max_upload_bytes {
            return Err(AppError::new(ErrorName::UploadTooLarge).with_detail(format!("{} bytes, limit {}", bytes.len(), self.max_upload_bytes)));
        }
        let header = &bytes[..bytes.len().min(PDF_HEADER_SEARCH_BYTES)];
        if !header.windows(PDF_MAGIC.len()).any(|window| window == PDF_MAGIC) {
            return Err(AppError::new(ErrorName::PdfInvalid).with_detail("no %PDF- header"));
        }
        Ok(())
    }

    /// The stored document's summary when these bytes are already in the library (re-cleaned first if outdated and possible, also when that
    /// failed before). A saved PDF that was damaged is replaced by them.
    fn reopen(&self, cancellation: &Cancellation, id: &DocumentId, pdf: &[u8], now: Timestamp) -> AppResult<Option<DocumentSummary>> {
        let summary = self.deps.reader.find_summary(id)?;
        info!(service = Self::NAME, doc_id = %id, found = summary.is_some(), "library summary looked up");
        let Some(summary) = summary else {
            return Ok(None);
        };
        let stored = self.deps.reader.find(id)?;
        info!(service = Self::NAME, doc_id = %id, found = stored.is_some(), cleaner_version = stored.as_ref().map(|document| document.cleaner_version), "stored document loaded");
        let Some(stored) = stored else {
            return Ok(None);
        };

        match self.deps.writer.mend_original_pdf(id, pdf) {
            Ok(is_mended) => info!(service = Self::NAME, doc_id = %id, is_mended, "saved pdf compared with the added one"),
            Err(error) => warn!(service = Self::NAME, doc_id = %id, error = %error, "the saved pdf can't be mended"),
        }
        if self.deps.pipeline.is_outdated(&stored) {
            let forgotten = self.deps.writer.update_meta(id, &mut |meta| {
                meta.failed_update = None;
                Ok(())
            });
            opens_without_room(id, forgotten)?;
            let meta = DocumentMeta { last_opened_at: now, ..meta_of(&summary) };
            // The upload has the same bytes as the saved original.pdf (same sha256), so it is cleaned directly.
            let updated = self.deps.pipeline.reclean(self.deps.writer.as_ref(), self.deps.retention.as_ref(), &stored, pdf, meta, cancellation)?;
            if let Some((document, meta)) = updated {
                return Ok(Some(summarize(&document, &meta)));
            }
        }

        opens_without_room(id, self.deps.writer.mark_opened(id, now))?;
        info!(service = Self::NAME, doc_id = %id, "document opened");
        Ok(Some(DocumentSummary { last_opened_at: now, ..summary }))
    }
}

impl UseCase for ImportPdf {
    const NAME: &'static str = "ImportPdf";
    type Args = ImportPdfArgs;
    type Output = ImportedPdf;

    fn run(&self, ctx: &RequestContext, args: ImportPdfArgs) -> AppResult<ImportedPdf> {
        let file_name = normalize_file_name(&args.file_name);
        info!(service = Self::NAME, request_id = %ctx.request_id, bytes = args.bytes.len(), "importing pdf");

        self.check_pdf(&args.bytes)?;
        let id = self.hasher.document_id(&args.bytes)?;
        let now = self.deps.clock.now();
        info!(service = Self::NAME, doc_id = %id, "pdf accepted");

        let opening = self.deps.openings.enter(&id, &ctx.cancellation)?;
        let cancellation = opening.cancellation();
        // Removed but not deleted yet (the undo window): it comes back as it was, without cleaning it again.
        let was_removed = self.deps.reader.list_removed()?.contains(&id);
        if was_removed {
            self.deps.writer.set_removed(&id, None)?;
            info!(service = Self::NAME, doc_id = %id, "removed document restored by its import");
        }

        let imported = self.import(cancellation, &id, &file_name, &args.bytes, now);
        match &imported {
            Ok(imported) => info!(service = Self::NAME, doc_id = %id, already_in_library = imported.already_in_library, "pdf import finished"),
            Err(error) if error.is(ErrorName::RequestCancelled) => {
                info!(service = Self::NAME, doc_id = %id, "pdf import cancelled");
                if was_removed && self.deps.reader.find_summary(&id)?.is_some() {
                    self.deps.writer.set_removed(&id, Some(now))?;
                }
            }
            Err(_) => {}
        }
        imported
    }
}

/// Keeps only the base name (browsers may send a path) and trims it.
fn normalize_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    if base.is_empty() { FALLBACK_FILE_NAME.to_string() } else { base.to_string() }
}

#[cfg(test)]
mod tests {
    use lectrice_domain::{AudioCache, AudioKey, Cancellation, DocumentReader, DocumentWriter, EncodedImage, ImageFormat, ImageId, SentenceId};

    use super::*;
    use crate::documents::fakes::{FakeHasher, Library, PDF_BYTES, Step, at};
    use crate::documents::{GetDocument, GetDocumentArgs};
    use crate::speech::fakes::key_for;

    const MAX_BYTES: usize = 1024;

    fn import(library: &Library, file_name: &str, bytes: &[u8]) -> AppResult<ImportedPdf> {
        import_until(library, &Cancellation::default(), file_name, bytes)
    }

    fn import_until(library: &Library, cancellation: &Cancellation, file_name: &str, bytes: &[u8]) -> AppResult<ImportedPdf> {
        let service = ImportPdf::new(Arc::new(FakeHasher), library.deps(), library.restored_places(), MAX_BYTES);
        service.run(&RequestContext::cancellable("test", cancellation.clone()), ImportPdfArgs { file_name: file_name.to_string(), bytes: bytes.to_vec() })
    }

    #[test]
    fn first_import_cleans_and_saves() {
        let library = Library::new(1);

        let imported = import(&library, "  /home/me/Book.pdf ", PDF_BYTES).unwrap();

        assert!(!imported.already_in_library);
        assert_eq!(imported.summary.source_file_name, "Book.pdf");
        assert_eq!(imported.summary.sentence_count, 5);
        assert_eq!(imported.summary.added_at, at(100));
        assert_eq!(imported.summary.id.as_str().len(), 64);
        assert_eq!(library.store.original_pdf(&imported.summary.id).as_deref(), Some(PDF_BYTES));
        assert_eq!(library.cleaner.calls(), 1);
    }

    #[test]
    fn second_import_is_already_in_library_without_cleaning_again() {
        let library = Library::new(1);
        let first = import(&library, "Book.pdf", PDF_BYTES).unwrap();
        library.clock.set(at(200));

        let second = import(&library, "Book.pdf", PDF_BYTES).unwrap();

        assert!(second.already_in_library);
        assert_eq!(second.summary.id, first.summary.id);
        assert_eq!(second.summary.last_opened_at, at(200));
        assert_eq!(library.store.summary(&first.summary.id).unwrap().last_opened_at, at(200));
        assert_eq!(library.cleaner.calls(), 1);
        assert_eq!(library.source.calls(), 1);
    }

    #[test]
    fn a_book_that_is_here_opens_from_its_pdf_on_a_full_disk() {
        let library = Library::new(1);
        let first = import(&library, "Book.pdf", PDF_BYTES).unwrap();
        library.store.refuse_changes_of(&first.summary.id);

        for version in [1, 2] {
            library.cleaner.set_version(version);
            let again = import(&library, "Book.pdf", PDF_BYTES).unwrap();
            assert_eq!((again.already_in_library, again.summary.cleaner_version), (true, 1), "cleaner {version}");
        }
    }

    #[test]
    fn renamed_file_has_the_same_id() {
        let library = Library::new(1);
        let first = import(&library, "Book.pdf", PDF_BYTES).unwrap();

        let renamed = import(&library, "copy of book (2).pdf", PDF_BYTES).unwrap();

        assert!(renamed.already_in_library);
        assert_eq!(renamed.summary.id, first.summary.id);
        assert_eq!(renamed.summary.source_file_name, "Book.pdf");
    }

    #[test]
    fn newer_cleaner_version_re_cleans_and_keeps_bookkeeping() {
        let library = Library::new(1);
        let first = import(&library, "Book.pdf", PDF_BYTES).unwrap();
        library.store.set_position(&first.summary.id, 2);
        library.cleaner.set_version(2);
        library.clock.set(at(300));

        let again = import(&library, "Book.pdf", PDF_BYTES).unwrap();

        assert!(again.already_in_library);
        assert_eq!(library.cleaner.calls(), 2);
        assert_eq!(library.store.document(&first.summary.id).unwrap().cleaner_version, 2);
        assert_eq!((again.summary.added_at, again.summary.last_opened_at), (at(100), at(300)));
        assert_eq!(again.summary.last_sentence_id.map(|id| id.0), Some(2));
    }

    /// Importing a book that is removed but not deleted yet restores it, with its position, without cleaning.
    #[test]
    fn importing_a_removed_book_restores_it() {
        let library = Library::new(1);
        let first = import(&library, "Book.pdf", PDF_BYTES).unwrap();
        library.store.set_position(&first.summary.id, 2);
        library.store.set_removed(&first.summary.id, Some(at(150))).unwrap();

        let again = import(&library, "Book.pdf", PDF_BYTES).unwrap();

        assert!(again.already_in_library);
        assert_eq!(again.summary.last_sentence_id.map(|id| id.0), Some(2));
        assert_eq!(library.cleaner.calls(), 1);
        assert!(library.store.list_removed().unwrap().is_empty());
    }

    #[test]
    fn the_summary_carries_the_cleaner_version() {
        let library = Library::new(3);

        assert_eq!(import(&library, "Book.pdf", PDF_BYTES).unwrap().summary.cleaner_version, 3);
    }

    #[test]
    fn a_failed_import_leaves_no_pictures_behind() {
        let library = Library::new(1);
        let id = FakeHasher.document_id(PDF_BYTES).unwrap();
        let picture = EncodedImage { id: ImageId::from_digest(&[1; 32], ImageFormat::Png), width: 3, height: 2, bytes: vec![1] };
        library.store.save_image(&id, &picture).unwrap();
        library.store.fail_next_save();

        assert!(import(&library, "Book.pdf", PDF_BYTES).is_err());

        assert_eq!(library.store.image_count(), 0);
        assert!(!import(&library, "Book.pdf", PDF_BYTES).unwrap().already_in_library);
    }

    /// Cancels the import of `PDF_BYTES` in the middle of `step`.
    fn cancel_at(library: &Library, step: Step) -> AppResult<ImportedPdf> {
        let cancellation = Cancellation::default();
        library.hook.set({
            let cancellation = cancellation.clone();
            move |reached| {
                if reached == step {
                    cancellation.cancel();
                    // Pressing it twice changes nothing.
                    cancellation.cancel();
                }
            }
        });
        let outcome = import_until(library, &cancellation, "Book.pdf", PDF_BYTES);
        library.hook.clear();
        outcome
    }

    fn assert_nothing_left(library: &Library) {
        let id = FakeHasher.document_id(PDF_BYTES).unwrap();
        assert!(!library.store.contains(&id));
        assert_eq!((library.store.image_count(), library.store.find_pending_figures(&id).unwrap()), (0, None));
    }

    #[test]
    fn a_cancelled_import_leaves_nothing_at_any_step_and_the_next_starts_from_zero() {
        for step in [Step::Reading, Step::Cleaning, Step::Splitting, Step::Drawing, Step::Saving, Step::Saved] {
            let library = Library::new(1);
            library.cleaner.set_figures(3);
            library.source.set_undrawable(&[2]);

            assert_eq!(cancel_at(&library, step).unwrap_err().primary(), ErrorName::RequestCancelled, "{step:?}");

            assert_nothing_left(&library);
            assert!(step != Step::Splitting || library.source.drawings() == 0, "it ends at once, not after the last sentence");
            let reads = library.source.calls();
            let again = import(&library, "Book.pdf", PDF_BYTES).unwrap();
            assert!(!again.already_in_library, "{step:?}");
            assert_eq!((library.source.calls(), library.store.image_count()), (reads + 1, 2));
        }
    }

    #[test]
    fn a_cancel_after_the_import_has_answered_changes_nothing() {
        let library = Library::new(1);
        let cancellation = Cancellation::default();
        let imported = import_until(&library, &cancellation, "Book.pdf", PDF_BYTES).unwrap();

        cancellation.cancel();

        assert!(library.store.contains(&imported.summary.id));
    }

    #[test]
    fn cancelling_one_of_two_imports_of_a_file_leaves_the_other_its_book() {
        let library = Library::new(1);
        library.cleaner.set_figures(3);
        let first = Cancellation::default();
        std::thread::scope(|scope| {
            let (drew, has_drawn) = std::sync::mpsc::sync_channel(1);
            let (go_on, may_go_on) = std::sync::mpsc::channel::<()>();
            let may_go_on = std::sync::Mutex::new(may_go_on);
            library.hook.set(move |step| {
                // The first import stops here; the second finds the channel closed.
                if step == Step::Drawing && drew.try_send(()).is_ok() {
                    let _ = may_go_on.lock().unwrap().recv();
                }
            });
            let cancelled = scope.spawn(|| import_until(&library, &first, "Book.pdf", PDF_BYTES));
            has_drawn.recv().unwrap();
            let wanted = scope.spawn(|| import(&library, "Book.pdf", PDF_BYTES));
            std::thread::sleep(std::time::Duration::from_millis(100));
            assert_eq!(library.source.calls(), 1, "the second waits for the first");

            first.cancel();
            drop(has_drawn);
            drop(go_on);

            assert_eq!(cancelled.join().unwrap().unwrap_err().primary(), ErrorName::RequestCancelled);
            assert!(!wanted.join().unwrap().unwrap().already_in_library);
        });
        assert_eq!(library.store.image_count(), 3);
        let id = FakeHasher.document_id(PDF_BYTES).unwrap();
        assert!(library.store.contains(&id));
    }

    #[test]
    fn a_cancelled_update_keeps_the_old_book_its_place_and_its_audio() {
        for step in [Step::Reading, Step::Cleaning, Step::Splitting, Step::Drawing] {
            let library = Library::new(1);
            library.cleaner.set_figures(1);
            let id = import(&library, "Book.pdf", PDF_BYTES).unwrap().summary.id;
            library.store.set_position(&id, 2);
            let clip = AudioKey { document_id: id.clone(), cleaner_version: 1, ..key_for(0) };
            library.audio.put(&clip, b"clip").unwrap();
            let (document, summary) = (library.store.document(&id), library.store.summary(&id));
            library.cleaner.set_version(2);
            library.cleaner.set_figures(3);
            library.clock.set(at(300));

            assert_eq!(cancel_at(&library, step).unwrap_err().primary(), ErrorName::RequestCancelled, "{step:?}");

            assert_eq!((library.store.document(&id), library.store.summary(&id)), (document, summary));
            assert_eq!((library.store.image_count(), library.audio.keys()), (1, vec![clip]));
            let updated = import(&library, "Book.pdf", PDF_BYTES).unwrap();
            assert_eq!((updated.summary.cleaner_version, updated.summary.last_sentence_id), (2, Some(SentenceId(2))), "offered again");
        }
    }

    /// As when it is opened from the library.
    #[test]
    fn importing_a_book_whose_update_fails_opens_it_as_it_was_saved() {
        let library = Library::new(1);
        let id = import(&library, "Book.pdf", PDF_BYTES).unwrap().summary.id;
        library.store.set_position(&id, 2);
        library.cleaner.set_version(2);
        library.clock.set(at(300));
        library.source.fail_with(Some(ErrorName::NotEnoughMemory));

        let again = import(&library, "Book.pdf", PDF_BYTES).unwrap();

        assert!(again.already_in_library);
        assert_eq!((again.summary.cleaner_version, again.summary.last_sentence_id), (1, Some(SentenceId(2))));
        assert_eq!((&again.summary.last_opened_at, library.store.document(&id).unwrap().cleaner_version), (&at(300), 1));
    }

    /// The saved copy was cut or changed on the disk, so every update failed.
    #[test]
    fn adding_a_pdf_again_replaces_a_damaged_copy_and_tries_the_update_again() {
        let library = Library::new(1);
        let id = import(&library, "Book.pdf", PDF_BYTES).unwrap().summary.id;
        library.store.damage_pdf(&id);
        library.cleaner.set_version(2);
        library.source.fail_with(Some(ErrorName::PdfInvalid));
        let open = || GetDocument::new(library.deps()).run(&RequestContext::new("test"), GetDocumentArgs { id: id.clone() }).unwrap().document.cleaner_version;
        assert_eq!((open(), open(), library.source.calls()), (1, 1, 2));

        library.source.fail_with(Some(ErrorName::NotEnoughMemory));
        assert!(import(&library, "Book.pdf", PDF_BYTES).unwrap().already_in_library);

        assert_eq!(library.store.original_pdf(&id).as_deref(), Some(PDF_BYTES));
        library.source.fail_with(None);
        assert_eq!(open(), 2, "its PDF is another one now, so the failure before says nothing");
    }

    #[test]
    fn a_new_book_that_cannot_be_read_is_an_error_and_leaves_nothing() {
        let library = Library::new(1);
        library.source.fail_with(Some(ErrorName::NotEnoughMemory));

        assert_eq!(import(&library, "Book.pdf", PDF_BYTES).unwrap_err().primary(), ErrorName::NotEnoughMemory);

        assert_nothing_left(&library);
    }

    /// The book was on its way out; opening its PDF would have brought it back, and that was cancelled.
    #[test]
    fn a_removed_book_stays_removed_when_its_import_is_cancelled() {
        let library = Library::new(1);
        let id = import(&library, "Book.pdf", PDF_BYTES).unwrap().summary.id;
        library.store.set_removed(&id, Some(at(150))).unwrap();
        library.cleaner.set_version(2);

        assert!(cancel_at(&library, Step::Cleaning).is_err());

        assert_eq!(library.store.list_removed().unwrap(), std::slice::from_ref(&id));
        assert_eq!(library.store.document(&id).unwrap().cleaner_version, 1);
    }

    #[test]
    fn not_a_pdf_is_pdf_invalid() {
        let library = Library::new(1);

        let error = import(&library, "notes.txt", b"hello, this is text").unwrap_err();

        assert_eq!(error.primary(), ErrorName::PdfInvalid);
        assert_eq!(library.source.calls(), 0);
    }

    #[test]
    fn header_after_leading_junk_is_accepted() {
        let library = Library::new(1);

        let imported = import(&library, "junk.pdf", b"\x00\x00junk%PDF-1.4 rest").unwrap();

        assert!(!imported.already_in_library);
    }

    #[test]
    fn too_large_and_empty_uploads_are_rejected() {
        let library = Library::new(1);
        let mut large = PDF_BYTES.to_vec();
        large.resize(MAX_BYTES + 1, b' ');

        assert_eq!(import(&library, "big.pdf", &large).unwrap_err().primary(), ErrorName::UploadTooLarge);
        assert_eq!(import(&library, "empty.pdf", b"").unwrap_err().primary(), ErrorName::UploadMissingFile);
    }

    #[test]
    fn file_name_falls_back_when_blank() {
        assert_eq!(normalize_file_name("  "), FALLBACK_FILE_NAME);
        assert_eq!(normalize_file_name("C:\\fakepath\\Book.pdf"), "Book.pdf");
    }

    /// As in the library: it is listed nowhere, and only adding its PDF again touches it.
    #[test]
    fn adding_the_pdf_of_a_damaged_book_repairs_it_with_what_can_be_read() {
        let library = Library::new(1);
        library.cleaner.set_figures(2);
        let id = import(&library, "Book.pdf", PDF_BYTES).unwrap().summary.id;
        library.store.set_position(&id, 2);
        library.store.set_custom_title(&id, Some("Shore Birds")).unwrap();
        library.store.damage(&id);
        library.cleaner.set_version(2);
        library.clock.set(at(300));

        assert!(cancel_at(&library, Step::Cleaning).is_err());
        assert!(library.store.find_summary(&id).is_err(), "a cancelled repair changes nothing");
        let repaired = import(&library, "Book.pdf", PDF_BYTES).unwrap();

        assert!(!repaired.already_in_library);
        let summary = library.store.find_summary(&id).unwrap().unwrap();
        assert_eq!(repaired.summary, summary);
        assert_eq!((summary.title.as_str(), summary.last_sentence_id, summary.cleaner_version), ("Shore Birds", Some(SentenceId(2)), 2));
        assert_eq!((summary.added_at, summary.last_opened_at, library.store.image_count()), (at(100), at(300), 2));
        assert!(import(&library, "Book.pdf", PDF_BYTES).unwrap().already_in_library);
    }
}
