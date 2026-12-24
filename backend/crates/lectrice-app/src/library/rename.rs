use std::sync::Arc;

use lectrice_domain::{AppError, AppResult, DocumentId, DocumentReader, DocumentSummary, DocumentWriter, ErrorName, MAX_BOOK_NAME_CHARS, clean_name};
use tracing::info;

use crate::exports::ExportJobs;
use crate::{RequestContext, UseCase};

#[derive(Clone)]
pub struct RenameDocumentArgs {
    pub id: DocumentId,
    /// As typed; `None` goes back to the PDF's own title.
    pub title: Option<String>,
}

/// Gives a book a name of its own and returns its summary. Unfinished exports take the name along; finished files keep theirs. A name
/// with nothing to see in it is refused with `RequestInvalid`, a long one is cut.
pub struct RenameDocument {
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
    jobs: Arc<ExportJobs>,
}

impl RenameDocument {
    pub fn new(reader: Arc<dyn DocumentReader>, writer: Arc<dyn DocumentWriter>, jobs: Arc<ExportJobs>) -> Self {
        Self { reader, writer, jobs }
    }

    fn listed(&self, id: &DocumentId) -> AppResult<DocumentSummary> {
        self.reader.find_summary(id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))
    }
}

impl UseCase for RenameDocument {
    const NAME: &'static str = "RenameDocument";
    type Args = RenameDocumentArgs;
    type Output = DocumentSummary;

    fn run(&self, ctx: &RequestContext, args: RenameDocumentArgs) -> AppResult<DocumentSummary> {
        let RenameDocumentArgs { id, title } = args;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, is_reset = title.is_none(), "renaming document");
        let empty = || AppError::new(ErrorName::RequestInvalid).with_detail("the name has no visible characters");
        let title = title.map(|raw| clean_name(&raw, MAX_BOOK_NAME_CHARS).ok_or_else(empty)).transpose()?;
        self.listed(&id)?;

        self.writer.set_custom_title(&id, title.as_deref())?;
        let summary = self.listed(&id)?;
        let exports = self.jobs.rename_document(&id)?;
        info!(service = Self::NAME, doc_id = %id, title_chars = title.map(|title| title.chars().count()), exports, "document renamed");
        Ok(summary)
    }
}
