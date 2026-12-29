use std::sync::Arc;

use lectrice_domain::{AppError, AppResult, Cancellation, Document, DocumentId, DocumentMeta, DocumentSummary, ErrorName, SentenceId, Timestamp};
use tracing::{info, warn};

use super::deps::DocumentDeps;
use super::figure_redraw::FigureRedraw;
use super::openings::opens_without_room;
use super::pipeline::meta_of;
use crate::{RequestContext, UseCase};

#[derive(Debug, Clone)]
pub struct GetDocumentArgs {
    pub id: DocumentId,
}

/// The full document plus where the listener stopped, so the reader can offer "continue".
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedDocument {
    pub document: Document,
    pub last_sentence_id: Option<SentenceId>,
    pub listened_at: Option<Timestamp>,
}

/// Loads a saved document and marks it opened. An outdated one is re-cleaned from its original PDF first. Cancelled meanwhile, it
/// stays as it was; when it can't be cleaned again, it opens as it was. The next opening tries again, unless the PDF itself is the reason:
/// then the next cleaner does, or adding the PDF once more. Figures that are still to be drawn are drawn in the background, for the next
/// time. A full disk keeps nobody from reading: only the time of the opening is lost.
pub struct GetDocument {
    deps: DocumentDeps,
    redraw: Arc<FigureRedraw>,
}

impl GetDocument {
    pub fn new(deps: DocumentDeps) -> Self {
        let redraw = FigureRedraw::new(deps.pipeline.clone(), deps.reader.clone(), deps.writer.clone());
        Self { deps, redraw }
    }

    /// The text comes first. When another caller's update is saved between the two, the text is an outdated one, so both are read again. The
    /// other way around, the new text would open at a place of the old one.
    fn load(&self, id: &DocumentId) -> AppResult<(DocumentSummary, Document)> {
        let stored = self.deps.reader.find(id)?;
        info!(service = Self::NAME, doc_id = %id, found = stored.is_some(), cleaner_version = stored.as_ref().map(|document| document.cleaner_version), "stored document loaded");
        let Some(stored) = stored else {
            return Err(AppError::new(ErrorName::DocumentNotFound));
        };
        let summary = self.deps.reader.find_summary(id)?;
        info!(service = Self::NAME, doc_id = %id, found = summary.is_some(), "library summary looked up");
        let summary = summary.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound).with_detail("removed just now"))?;
        Ok((summary, stored))
    }

    fn is_due(&self, stored: &Document) -> AppResult<bool> {
        self.deps.pipeline.updates_when_opened(self.deps.reader.as_ref(), &stored.id, stored.cleaner_version)
    }

    /// `None` when the book can't be cleaned again now: it opens as it was saved.
    fn reclean(&self, stale: &Document, meta: DocumentMeta, cancellation: &Cancellation) -> AppResult<Option<OpenedDocument>> {
        let pdf = self.deps.reader.find_original_pdf(&stale.id)?;
        info!(service = Self::NAME, doc_id = %stale.id, found = pdf.is_some(), bytes = pdf.as_ref().map(Vec::len), "original pdf loaded");
        let Some(pdf) = pdf else {
            warn!(service = Self::NAME, doc_id = %stale.id, "original.pdf is missing, the book opens as it was saved");
            return Ok(None);
        };

        let updated = self.deps.pipeline.reclean(self.deps.writer.as_ref(), self.deps.retention.as_ref(), stale, &pdf, meta, cancellation)?;
        Ok(updated.map(|(mut document, meta)| {
            document.title = meta.shown_title(&document.title).to_string();
            OpenedDocument { document, last_sentence_id: meta.last_sentence_id, listened_at: meta.listened_at }
        }))
    }
}

impl UseCase for GetDocument {
    const NAME: &'static str = "GetDocument";
    type Args = GetDocumentArgs;
    type Output = OpenedDocument;

    fn run(&self, ctx: &RequestContext, args: GetDocumentArgs) -> AppResult<OpenedDocument> {
        let id = args.id;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, "getting document");

        let now = self.deps.clock.now();
        let (mut summary, mut stored) = self.load(&id)?;
        if self.is_due(&stored)? {
            let opening = self.deps.openings.enter(&id, &ctx.cancellation)?;
            // Another caller may have cleaned it while this one waited.
            (summary, stored) = self.load(&id)?;
            if self.is_due(&stored)? {
                let cleaned = self.reclean(&stored, DocumentMeta { last_opened_at: now, ..meta_of(&summary) }, opening.cancellation());
                let is_given_up = cleaned.as_ref().is_err_and(|error| error.is(ErrorName::RequestCancelled));
                if is_given_up && !ctx.cancellation.is_cancelled() && self.deps.reader.find_summary(&id)?.is_none() {
                    return Err(AppError::new(ErrorName::DocumentNotFound).with_detail("removed while it was cleaned again"));
                }
                if let Some(updated) = cleaned? {
                    return Ok(updated);
                }
                // What is saved by now: an update can fail in its last step.
                (summary, stored) = self.load(&id)?;
            }
        }

        opens_without_room(&id, self.deps.writer.mark_opened(&id, now))?;
        info!(service = Self::NAME, doc_id = %id, blocks = stored.blocks.len(), "document opened");
        self.redraw.start_if_pending(&stored);
        Ok(OpenedDocument { document: stored, last_sentence_id: summary.last_sentence_id, listened_at: summary.listened_at })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use lectrice_domain::{AudioCache, AudioKey, AudioRetention, BlockKind, DocumentReader, DocumentWriter};

    use super::*;
    use crate::documents::GetDocumentSummary;
    use crate::documents::fakes::{Library, PDF_BYTES, Step, at, id_for};
    use crate::speech::fakes::key_for;

    fn get(library: &Library, id: DocumentId) -> AppResult<OpenedDocument> {
        get_until(library, &Cancellation::default(), id)
    }

    fn get_until(library: &Library, cancellation: &Cancellation, id: DocumentId) -> AppResult<OpenedDocument> {
        let service = GetDocument::new(library.deps());
        service.run(&RequestContext::cancellable("test", cancellation.clone()), GetDocumentArgs { id })
    }

    #[test]
    fn returns_the_document_with_its_position_and_marks_it_opened() {
        let library = Library::new(1);
        let id = library.add_book();
        library.store.set_position(&id, 3);
        library.clock.set(at(500));

        let opened = get(&library, id.clone()).unwrap();

        assert_eq!(opened.document, library.store.document(&id).unwrap());
        assert_eq!(opened.last_sentence_id, Some(SentenceId(3)));
        assert_eq!(library.store.summary(&id).unwrap().last_opened_at, at(500));
        assert_eq!(library.cleaner.calls(), 1);
    }

    #[test]
    fn a_full_disk_opens_the_book_as_it_is_saved() {
        let library = Library::new(1);
        let id = library.add_book();
        library.store.set_position(&id, 3);
        library.store.refuse_changes_of(&id);
        library.clock.set(at(500));

        for (version, case) in [(1, "nothing but the time of the opening to save"), (2, "a newer cleaner, too")] {
            library.cleaner.set_version(version);
            let opened = get(&library, id.clone()).unwrap();
            assert_eq!((opened.document.cleaner_version, opened.last_sentence_id), (1, Some(SentenceId(3))), "{case}");
            assert_ne!(library.store.summary(&id).unwrap().last_opened_at, at(500), "{case}");
        }
    }

    #[test]
    fn unknown_id_is_document_not_found() {
        let library = Library::new(1);

        let error = get(&library, id_for(9)).unwrap_err();

        assert_eq!(error.primary(), ErrorName::DocumentNotFound);
    }

    #[test]
    fn outdated_document_is_re_cleaned_from_the_saved_pdf() {
        let library = Library::new(1);
        let id = library.add_book();
        library.store.set_position(&id, 4);
        library.cleaner.set_version(2);
        library.clock.set(at(600));

        let opened = get(&library, id.clone()).unwrap();

        assert_eq!(opened.document.cleaner_version, 2);
        assert_eq!(opened.last_sentence_id, Some(SentenceId(4)));
        assert_eq!(library.cleaner.calls(), 2);
        assert_eq!(library.source.calls(), 2);
        let summary = library.store.summary(&id).unwrap();
        assert_eq!((summary.added_at, summary.last_opened_at), (at(100), at(600)));
        assert_eq!(library.store.document(&id).unwrap().cleaner_version, 2);
    }

    #[test]
    fn a_re_cleaned_book_keeps_its_own_name_and_the_time_of_its_place() {
        let library = Library::new(1);
        let id = library.add_book();
        library.store.save_place(&id, 2, Some(at(300)));
        library.store.set_custom_title(&id, Some("Shore Birds")).unwrap();
        library.cleaner.set_version(2);

        let opened = get(&library, id.clone()).unwrap();

        assert_eq!((opened.document.cleaner_version, opened.document.title.as_str()), (2, "Shore Birds"));
        assert_eq!((opened.last_sentence_id, opened.listened_at), (Some(SentenceId(2)), Some(at(300))));
        let summary = library.store.summary(&id).unwrap();
        assert_eq!((summary.title.as_str(), summary.pdf_title.as_str(), summary.listened_at), ("Shore Birds", "Fake Book", Some(at(300))));
        assert_eq!(library.store.document(&id).unwrap().title, "Fake Book");
        assert_eq!(get(&library, id).unwrap(), opened, "opening it again gives the same");
    }

    #[test]
    fn a_cancelled_update_leaves_the_book_as_it_was_and_the_next_opening_updates_it() {
        let library = Library::new(1);
        library.cleaner.set_figures(1);
        let id = library.add_book();
        library.store.set_position(&id, 4);
        let (document, summary) = (library.store.document(&id), library.store.summary(&id));
        library.cleaner.set_version(2);
        library.cleaner.set_figures(3);
        library.clock.set(at(600));
        let cancellation = Cancellation::default();
        library.hook.set({
            let cancellation = cancellation.clone();
            move |step| {
                if step == Step::Drawing {
                    cancellation.cancel();
                }
            }
        });

        let error = get_until(&library, &cancellation, id.clone()).unwrap_err();

        assert_eq!(error.primary(), ErrorName::RequestCancelled);
        assert_eq!((library.store.document(&id), library.store.summary(&id)), (document, summary));
        assert_eq!(library.store.image_count(), 1, "the update's pictures are gone, the book's own stays");
        library.hook.clear();
        assert_eq!(get(&library, id).unwrap().document.cleaner_version, 2);
    }

    /// Too little memory, a missing reader, one that died: the text saved before is as good as ever.
    #[test]
    fn a_book_whose_update_fails_opens_as_it_was_saved_and_the_next_opening_updates_it() {
        for failure in [ErrorName::NotEnoughMemory, ErrorName::PdfReaderMissing, ErrorName::PdfReadFailed, ErrorName::StorageFailed] {
            let library = Library::new(1);
            library.cleaner.set_figures(1);
            let id = library.add_book();
            library.store.set_position(&id, 4);
            let saved = library.store.document(&id).unwrap();
            let clip = AudioKey { document_id: id.clone(), cleaner_version: 1, ..key_for(0) };
            library.audio.put(&clip, b"clip").unwrap();
            library.cleaner.set_version(2);
            library.cleaner.set_figures(3);
            library.clock.set(at(600));
            if failure == ErrorName::StorageFailed {
                library.store.fail_next_save()
            } else {
                library.source.fail_with(Some(failure))
            }

            let opened = get(&library, id.clone()).unwrap();

            assert_eq!((&opened.document, opened.last_sentence_id), (&saved, Some(SentenceId(4))), "{failure}");
            assert_eq!(library.store.summary(&id).unwrap().last_opened_at, at(600));
            assert_eq!((library.store.document(&id).unwrap(), library.audio.keys()), (saved, vec![clip]));
            library.source.fail_with(None);
            assert_eq!(get(&library, id).unwrap().document.cleaner_version, 2, "{failure}");
        }
    }

    /// Reading it can take minutes, and the text is as good as ever.
    #[test]
    fn an_update_that_the_pdf_never_gets_through_is_not_tried_at_every_opening() {
        let failures = [ErrorName::PdfTooComplex, ErrorName::PdfInvalid, ErrorName::PdfNoText, ErrorName::PdfEncrypted, ErrorName::PdfReadFailed];
        for (failure, tries) in failures.into_iter().zip([1, 1, 1, 1, 3]) {
            let library = Library::new(1);
            let id = library.add_book();
            library.store.set_position(&id, 4);
            library.cleaner.set_version(2);
            library.source.fail_with(Some(failure));
            let is_outdated = || {
                let service = GetDocumentSummary::new(library.pipeline(), library.reader(), library.writer());
                service.run(&RequestContext::new("test"), id.clone()).unwrap().is_outdated
            };

            assert!(is_outdated());
            for _ in 0..5 {
                let opened = get(&library, id.clone()).unwrap();
                assert_eq!((opened.document.cleaner_version, opened.last_sentence_id), (1, Some(SentenceId(4))));
            }
            assert_eq!(library.source.calls(), 1 + tries, "{failure}: the import and {tries} tries");
            assert!(!is_outdated(), "{failure}: opening it takes no time");

            library.cleaner.set_version(3);
            assert!(is_outdated());
            get(&library, id.clone()).unwrap();
            assert_eq!(library.source.calls(), 2 + tries, "{failure}: a newer cleaner has its own tries");
            library.source.fail_with(None);
            library.cleaner.set_version(4);
            assert_eq!(get(&library, id.clone()).unwrap().document.cleaner_version, 4);
            assert_eq!(library.store.find_meta(&id).unwrap().unwrap().failed_update, None);
        }
    }

    #[test]
    fn two_openings_of_an_outdated_book_clean_it_once() {
        let library = Library::new(1);
        let id = library.add_book();
        library.cleaner.set_version(2);
        library.hook.set(|step| {
            if step == Step::Reading {
                std::thread::sleep(Duration::from_millis(100));
            }
        });

        std::thread::scope(|scope| {
            let openings: Vec<_> = (0..2).map(|_| scope.spawn(|| get(&library, id.clone()).unwrap().document.cleaner_version)).collect();
            assert!(openings.into_iter().all(|opening| opening.join().unwrap() == 2));
        });

        assert_eq!(library.cleaner.calls(), 2, "one import, one update");
    }

    #[test]
    fn an_update_that_is_saved_while_the_book_is_read_brings_its_places() {
        let library = Library::new(1);
        let id = library.add_book();
        library.store.set_position(&id, 4);
        library.cleaner.set_version(2);
        let (store, book, is_due) = (library.store.clone(), id.clone(), AtomicBool::new(true));
        library.hook.set(move |step| {
            if step == Step::Read && is_due.swap(false, Ordering::SeqCst) {
                let updated = Document { cleaner_version: 2, ..store.document(&book).unwrap() };
                store.replace(&updated, PDF_BYTES, &DocumentMeta::added(at(100)), &|id| id.0.checked_sub(1).map(SentenceId)).unwrap();
            }
        });

        let opened = get(&library, id).unwrap();

        assert_eq!((opened.document.cleaner_version, opened.last_sentence_id), (2, Some(SentenceId(3))));
        assert_eq!(library.cleaner.calls(), 1, "it was updated already");
    }

    #[test]
    fn opening_a_book_draws_its_missing_figures_for_the_next_time() {
        let library = Library::new(1);
        library.cleaner.set_figures(2);
        library.source.set_undrawable(&[2]);
        let id = library.add_book();
        library.source.set_undrawable(&[]);
        let missing = |document: &Document| document.blocks.iter().filter(|block| block.kind == BlockKind::Figure && block.image.is_none()).count();

        assert_eq!(missing(&get(&library, id.clone()).unwrap().document), 1, "the book doesn't wait for them");

        let started = Instant::now();
        while missing(&library.store.document(&id).unwrap()) > 0 && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(missing(&get(&library, id).unwrap().document), 0);
    }

    #[test]
    fn re_cleaning_deletes_the_books_old_audio_and_opening_it_again_keeps_the_new() {
        let library = Library::new(1);
        let id = library.add_book();
        let clip = |id: &DocumentId, cleaner_version| AudioKey { document_id: id.clone(), cleaner_version, ..key_for(0) };
        let other = clip(&id_for(9), 1);
        library.audio.put(&clip(&id, 1), b"old").unwrap();
        library.audio.put(&other, b"other book").unwrap();
        library.audio.pin(&clip(&id, 1), SentenceId(0), SentenceId(3)).unwrap();
        library.cleaner.set_version(2);

        get(&library, id.clone()).unwrap();
        assert_eq!(library.audio.keys(), std::slice::from_ref(&other));
        assert!(library.audio.pins().is_empty());

        library.audio.put(&clip(&id, 2), b"new").unwrap();
        get(&library, id).unwrap();
        assert_eq!(library.audio.keys().len(), 2);
    }

    #[test]
    fn a_document_saved_before_the_toc_existed_gains_one_when_re_cleaned() {
        let library = Library::new(1);
        let id = library.add_book();
        let saved_without_toc = Document { toc: Vec::new(), ..library.store.document(&id).unwrap() };
        let summary = library.store.summary(&id).unwrap();
        let meta = DocumentMeta { added_at: summary.added_at, last_opened_at: summary.last_opened_at, ..DocumentMeta::added(at(100)) };
        library.store.save(&saved_without_toc, PDF_BYTES, &meta).unwrap();
        library.cleaner.set_version(2);

        let opened = get(&library, id.clone()).unwrap();

        assert_eq!(opened.document.toc.iter().map(|entry| entry.title.as_str()).collect::<Vec<_>>(), ["Intro"]);
        assert_eq!(library.store.document(&id).unwrap().toc, opened.document.toc);
    }
}
