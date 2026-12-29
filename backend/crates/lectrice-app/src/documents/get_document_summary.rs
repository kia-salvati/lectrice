use std::sync::Arc;
use std::time::Instant;

use lectrice_domain::{AppError, AppResult, BookLength, DocumentId, DocumentReader, DocumentSummary, DocumentWriter, ErrorName};
use tracing::{info, warn};

use super::pipeline::DocumentPipeline;
use crate::speech::elapsed_ms;
use crate::{RequestContext, UseCase};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentOverview {
    pub summary: DocumentSummary,
    /// Opening the book cleans it again first, which takes seconds. Not for a book whose PDF the current cleaner couldn't get through.
    pub is_outdated: bool,
}

/// One book's summary without opening it, so the reader can say why opening takes long. A book that an older version saved says only after
/// this how much of it is left: its text is counted, once.
pub struct GetDocumentSummary {
    pipeline: Arc<DocumentPipeline>,
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
}

impl GetDocumentSummary {
    pub fn new(pipeline: Arc<DocumentPipeline>, reader: Arc<dyn DocumentReader>, writer: Arc<dyn DocumentWriter>) -> Self {
        Self { pipeline, reader, writer }
    }

    /// A text that can't be read costs the summary only its length: opening the book says what is wrong.
    fn count(&self, summary: &mut DocumentSummary) {
        let id = &summary.id;
        let started = Instant::now();
        let document = match self.reader.find_shared(id) {
            Ok(Some(document)) => document,
            Ok(None) => return,
            Err(error) => return warn!(service = Self::NAME, doc_id = %id, error = %error, "the text of a book can't be read to count it"),
        };
        let length = BookLength::of(&document);
        // The text may have been cleaned again since the summary was read; then its places are other ones.
        if !length.belongs_to(summary.cleaner_version, summary.sentence_count) {
            return;
        }
        match self.writer.save_length(id, &length) {
            Ok(()) => info!(service = Self::NAME, doc_id = %id, duration_ms = elapsed_ms(started), "the length of a book counted and saved"),
            Err(error) => warn!(service = Self::NAME, doc_id = %id, error = %error, "the length of a book could not be saved; it is counted again"),
        }
        summary.reading = Some(length.progress_at(summary.last_sentence_id));
    }
}

impl UseCase for GetDocumentSummary {
    const NAME: &'static str = "GetDocumentSummary";
    type Args = DocumentId;
    type Output = DocumentOverview;

    fn run(&self, ctx: &RequestContext, id: DocumentId) -> AppResult<DocumentOverview> {
        let mut summary = self.reader.find_summary(&id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        let is_outdated = self.pipeline.updates_when_opened(self.reader.as_ref(), &id, summary.cleaner_version)?;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, is_outdated, is_counted = summary.reading.is_some(), "document summary loaded");
        if summary.reading.is_none() {
            self.count(&mut summary);
        }
        Ok(DocumentOverview { summary, is_outdated })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::documents::fakes::{Library, id_for};

    fn service(library: &Library) -> GetDocumentSummary {
        GetDocumentSummary::new(library.pipeline(), library.reader(), library.writer())
    }

    #[test]
    fn says_whether_opening_cleans_the_book_again_and_opens_nothing() {
        let library = Library::new(1);
        let id = library.add_book();
        let service = service(&library);
        let ctx = RequestContext::new("test");

        assert!(!service.run(&ctx, id.clone()).unwrap().is_outdated);
        library.cleaner.set_version(2);
        let overview = service.run(&ctx, id.clone()).unwrap();

        assert!(overview.is_outdated);
        assert_eq!(Some(overview.summary), library.store.summary(&id));
        assert_eq!(library.cleaner.calls(), 1);
        assert_eq!(library.store.texts_read.load(Ordering::SeqCst), 0, "its length is known");
        assert_eq!(service.run(&ctx, id_for(9)).unwrap_err().primary(), ErrorName::DocumentNotFound);
    }

    #[test]
    fn a_book_of_an_older_version_is_counted_once() {
        let library = Library::new(1);
        let id = library.add_book();
        library.store.set_position(&id, 1);
        library.store.forget_length(&id);
        assert_eq!(library.store.summary(&id).unwrap().reading, None);
        let service = service(&library);
        let ctx = RequestContext::new("test");

        let first = service.run(&ctx, id.clone()).unwrap().summary.reading.unwrap();
        let second = service.run(&ctx, id.clone()).unwrap().summary.reading.unwrap();

        assert_eq!((first.left.text.chars, first.is_finished), ("One.Two.".len() as u64, false));
        assert_eq!((&first, library.store.texts_read.load(Ordering::SeqCst)), (&second, 1));
        assert_eq!(library.store.summary(&id).unwrap().reading, Some(first), "the list knows it now, too");
    }
}
