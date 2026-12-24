use std::sync::Arc;
use std::time::Duration;

use lectrice_domain::{AppError, AppResult, AudioEviction, AudioRetention, Clock, DocumentId, DocumentReader, DocumentSummary, DocumentWriter, ErrorName};
use tracing::{info, warn};

use crate::documents::{Openings, RestoredPlaces, SearchMemory};
use crate::exports::ExportJobs;
use crate::speech::ReadAhead;
use crate::{RequestContext, UseCase};

/// Hides a book from the library at once; nothing is deleted until [`PurgeRemovedDocuments`]. An update of the book is cancelled, which
/// leaves its old text for an undo, and its queued read-ahead stops. Its unfinished exports are the shell's to pause.
pub struct RemoveDocument {
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
    clock: Arc<dyn Clock>,
    /// `None` without a speech engine.
    read_ahead: Option<Arc<ReadAhead>>,
    search_memory: Arc<SearchMemory>,
    openings: Arc<Openings>,
}

impl RemoveDocument {
    pub fn new(
        reader: Arc<dyn DocumentReader>,
        writer: Arc<dyn DocumentWriter>,
        clock: Arc<dyn Clock>,
        read_ahead: Option<Arc<ReadAhead>>,
        search_memory: Arc<SearchMemory>,
        openings: Arc<Openings>,
    ) -> Self {
        Self { reader, writer, clock, read_ahead, search_memory, openings }
    }
}

impl UseCase for RemoveDocument {
    const NAME: &'static str = "RemoveDocument";
    type Args = DocumentId;
    type Output = ();

    fn run(&self, ctx: &RequestContext, id: DocumentId) -> AppResult<()> {
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, "removing document");
        if self.reader.find_summary(&id)?.is_none() {
            return Err(AppError::new(ErrorName::DocumentNotFound));
        }
        self.writer.set_removed(&id, Some(self.clock.now()))?;
        // From here on no update of it starts, so one that is under way is the last.
        let update_cancelled = self.openings.cancel(&id);
        self.search_memory.forget(&id);
        let cancelled = self.read_ahead.as_ref().map_or(0, |read_ahead| read_ahead.stop(&id));
        info!(service = Self::NAME, doc_id = %id, read_ahead_cancelled = cancelled, update_cancelled, "document marked removed");
        Ok(())
    }
}

/// Undoes [`RemoveDocument`] (before the purge) and returns the book's summary; a book that isn't removed is
/// returned as it is. Places that a backup restored while the book was removed are joined with it.
pub struct RestoreDocument {
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
    openings: Arc<Openings>,
    restored: Arc<RestoredPlaces>,
}

impl RestoreDocument {
    pub fn new(reader: Arc<dyn DocumentReader>, writer: Arc<dyn DocumentWriter>, openings: Arc<Openings>, restored: Arc<RestoredPlaces>) -> Self {
        Self { reader, writer, openings, restored }
    }
}

impl UseCase for RestoreDocument {
    const NAME: &'static str = "RestoreDocument";
    type Args = DocumentId;
    type Output = DocumentSummary;

    fn run(&self, ctx: &RequestContext, id: DocumentId) -> AppResult<DocumentSummary> {
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, "restoring document");
        let removed = self.reader.list_removed()?.contains(&id);
        if removed {
            self.writer.set_removed(&id, None)?;
            if self.restored.find(&id).is_some()
                && let Ok(_opening) = self.openings.enter(&id, &ctx.cancellation)
            {
                self.restored.join(&id);
            }
        }
        let summary = self.reader.find_summary(&id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        info!(service = Self::NAME, doc_id = %id, was_removed = removed, "document restored");
        Ok(summary)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PurgeRemovedDocumentsArgs {
    /// Removed books whose finished exports go too; the others' exports stay listed under their title.
    pub delete_exports_for: Vec<DocumentId>,
}

/// What a purge did, as counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PurgeReport {
    pub documents: usize,
    /// Documents that could not be deleted (they stay removed and are tried again by the next purge).
    pub failed: usize,
    pub exports_cancelled: usize,
    pub exports_deleted: usize,
    pub clips: usize,
}

/// Deletes every removed book for good, in an order that never leaves a runnable export or a listed half-book:
/// its unfinished exports (cancelled, parts deleted), its finished exports when asked, its audio, then its folder.
pub struct PurgeRemovedDocuments {
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
    retention: Arc<dyn AudioRetention>,
    jobs: Arc<ExportJobs>,
    openings: Arc<Openings>,
}

impl PurgeRemovedDocuments {
    pub fn new(
        reader: Arc<dyn DocumentReader>,
        writer: Arc<dyn DocumentWriter>,
        retention: Arc<dyn AudioRetention>,
        jobs: Arc<ExportJobs>,
        openings: Arc<Openings>,
    ) -> Self {
        Self { reader, writer, retention, jobs, openings }
    }

    /// Whether the book was deleted: one that is back in the library by now is left alone.
    fn purge(&self, ctx: &RequestContext, id: &DocumentId, delete_exports: bool, report: &mut PurgeReport) -> AppResult<bool> {
        if self.is_back(id)? {
            return Ok(false);
        }
        // What still works on the book ends first, or it would write the book again.
        let _opening = self.openings.enter(id, &ctx.cancellation)?;
        if self.is_back(id)? {
            return Ok(false);
        }
        let exports = self.jobs.purge_document(id, delete_exports)?;
        report.exports_cancelled += exports.cancelled;
        report.exports_deleted += exports.deleted;
        report.clips += self.retention.remove_document(id)?.evicted_clips();
        self.writer.delete(id).map(|()| true)
    }

    fn is_back(&self, id: &DocumentId) -> AppResult<bool> {
        Ok(self.reader.find_meta(id)?.is_some())
    }
}

impl UseCase for PurgeRemovedDocuments {
    const NAME: &'static str = "PurgeRemovedDocuments";
    type Args = PurgeRemovedDocumentsArgs;
    type Output = PurgeReport;

    fn run(&self, ctx: &RequestContext, args: PurgeRemovedDocumentsArgs) -> AppResult<PurgeReport> {
        let removed = self.reader.list_removed()?;
        info!(service = Self::NAME, request_id = %ctx.request_id, removed = removed.len(), delete_exports_for = args.delete_exports_for.len(), "purging removed documents");
        let mut report = PurgeReport::default();
        for id in removed {
            match self.purge(ctx, &id, args.delete_exports_for.contains(&id), &mut report) {
                Ok(false) => info!(service = Self::NAME, doc_id = %id, "removed document is back and stays"),
                Ok(true) => {
                    report.documents += 1;
                    info!(service = Self::NAME, doc_id = %id, "removed document deleted");
                }
                Err(error) => {
                    report.failed += 1;
                    warn!(service = Self::NAME, doc_id = %id, error = %error, "removed document could not be deleted; tried again at the next purge");
                }
            }
        }
        info!(
            service = Self::NAME,
            documents = report.documents,
            failed = report.failed,
            exports_cancelled = report.exports_cancelled,
            exports_deleted = report.exports_deleted,
            clips = report.clips,
            "removed documents purged"
        );
        Ok(report)
    }
}

/// Deletes the folders of imports that never came to a book, because the app ended in the middle of them, and takes the restored places
/// of books that are here out of the waiting list. An import had used them already; to be sure, they are joined with their book once more.
pub struct DeleteUnfinishedImports {
    writer: Arc<dyn DocumentWriter>,
    restored: Arc<RestoredPlaces>,
}

impl DeleteUnfinishedImports {
    pub fn new(writer: Arc<dyn DocumentWriter>, restored: Arc<RestoredPlaces>) -> Self {
        Self { writer, restored }
    }
}

impl UseCase for DeleteUnfinishedImports {
    const NAME: &'static str = "DeleteUnfinishedImports";
    /// How long a folder must have been left alone.
    type Args = Duration;
    type Output = usize;

    fn run(&self, ctx: &RequestContext, unchanged_for: Duration) -> AppResult<usize> {
        let deleted = self.writer.delete_unfinished(unchanged_for)?;
        let books_waiting = self.restored.join_all()?;
        info!(service = Self::NAME, request_id = %ctx.request_id, deleted, books_waiting, "unfinished imports deleted");
        Ok(deleted)
    }
}

/// Deletes one book's sentence audio, keeping the book ("Clear this book's audio").
pub struct ClearDocumentAudio {
    retention: Arc<dyn AudioRetention>,
}

impl ClearDocumentAudio {
    pub fn new(retention: Arc<dyn AudioRetention>) -> Self {
        Self { retention }
    }
}

impl UseCase for ClearDocumentAudio {
    const NAME: &'static str = "ClearDocumentAudio";
    type Args = DocumentId;
    type Output = AudioEviction;

    fn run(&self, ctx: &RequestContext, id: DocumentId) -> AppResult<AudioEviction> {
        let eviction = self.retention.remove_document(&id)?;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, clips = eviction.evicted_clips(), freed_bytes = eviction.freed_bytes, "document audio cleared");
        Ok(eviction)
    }
}
