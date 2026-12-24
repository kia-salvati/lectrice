use std::sync::Arc;

use lectrice_domain::{AppError, AppResult, DocumentId, DocumentReader, DocumentSummary, ErrorName};
use tracing::info;

use super::pipeline::DocumentPipeline;
use crate::{RequestContext, UseCase};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentOverview {
    pub summary: DocumentSummary,
    /// Opening the book cleans it again first, which takes seconds. Not for a book whose PDF the current cleaner couldn't get through.
    pub is_outdated: bool,
}

/// One book's summary without opening it, so the reader can say why opening takes long.
pub struct GetDocumentSummary {
    pipeline: Arc<DocumentPipeline>,
    reader: Arc<dyn DocumentReader>,
}

impl GetDocumentSummary {
    pub fn new(pipeline: Arc<DocumentPipeline>, reader: Arc<dyn DocumentReader>) -> Self {
        Self { pipeline, reader }
    }
}

impl UseCase for GetDocumentSummary {
    const NAME: &'static str = "GetDocumentSummary";
    type Args = DocumentId;
    type Output = DocumentOverview;

    fn run(&self, ctx: &RequestContext, id: DocumentId) -> AppResult<DocumentOverview> {
        let summary = self.reader.find_summary(&id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        let is_outdated = self.pipeline.updates_when_opened(self.reader.as_ref(), &id, summary.cleaner_version)?;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, is_outdated, "document summary loaded");
        Ok(DocumentOverview { summary, is_outdated })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::fakes::{Library, id_for};

    #[test]
    fn says_whether_opening_cleans_the_book_again_and_opens_nothing() {
        let library = Library::new(1);
        let id = library.add_book();
        let service = GetDocumentSummary::new(library.pipeline(), library.reader());
        let ctx = RequestContext::new("test");

        assert!(!service.run(&ctx, id.clone()).unwrap().is_outdated);
        library.cleaner.set_version(2);
        let overview = service.run(&ctx, id.clone()).unwrap();

        assert!(overview.is_outdated);
        assert_eq!(Some(overview.summary), library.store.summary(&id));
        assert_eq!(library.cleaner.calls(), 1);
        assert_eq!(service.run(&ctx, id_for(9)).unwrap_err().primary(), ErrorName::DocumentNotFound);
    }
}
