//! How restored places get from the list of those that wait for their PDF into the book.

use std::sync::{Arc, Weak};

use lectrice_domain::{AppError, AppResult, BackupBook, DocumentId, DocumentReader, DocumentWriter, ErrorName, PlaceFinder, WaitingPlaces};
use tracing::{info, warn};

use crate::exports::ExportJobs;

const NAME: &str = "RestoredPlaces";

/// Places, bookmarks and names that a backup brought for books that weren't here.
pub struct RestoredPlaces {
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
    waiting: Arc<dyn WaitingPlaces>,
    /// Not kept alive: a shell that changes its engine waits until the old export jobs are gone, and an import may still run then.
    jobs: Weak<ExportJobs>,
}

impl RestoredPlaces {
    pub fn new(reader: Arc<dyn DocumentReader>, writer: Arc<dyn DocumentWriter>, waiting: Arc<dyn WaitingPlaces>, jobs: &Arc<ExportJobs>) -> Self {
        Self { reader, writer, waiting, jobs: Arc::downgrade(jobs) }
    }

    /// What waits for this book. It can wait longer, so a failure stops nobody.
    pub(crate) fn find(&self, id: &DocumentId) -> Option<BackupBook> {
        let all = self.waiting.all().inspect_err(|error| warn!(service = NAME, doc_id = %id, error = %error, "waiting places can't be read"));
        all.ok()?.into_iter().find(|book| book.id == *id)
    }

    /// For a book whose places are saved with it. What stays in the list after a failure is joined once more, which changes nothing.
    pub(crate) fn take_out(&self, id: &DocumentId) {
        let taken = self.waiting.update(&mut |books| books.retain(|book| book.id != *id));
        info!(service = NAME, doc_id = %id, is_taken = taken.is_ok(), "restored places used");
    }

    /// Gives a listed book what waits for it, if anything does; its unfinished exports take a new name along. The caller has the document
    /// to itself ([`super::Openings`]). After a failure it goes on waiting, and nobody is stopped.
    pub(crate) fn join(&self, id: &DocumentId) {
        let Some(book) = self.find(id) else { return };
        if let Err(error) = self.join_book(id, &book) {
            warn!(service = NAME, doc_id = %id, error = %error, "restored places go on waiting");
        }
    }

    /// The same for every book that is here. Returns how many books still wait.
    pub(crate) fn join_all(&self) -> AppResult<usize> {
        for book in self.waiting.all()? {
            if matches!(self.reader.find_meta(&book.id), Ok(Some(_))) {
                self.join(&book.id);
            }
        }
        Ok(self.waiting.all()?.len())
    }

    fn join_book(&self, id: &DocumentId, book: &BackupBook) -> AppResult<()> {
        let document = self.reader.find_shared(id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        let places = PlaceFinder::new(&document);
        let mut is_renamed = false;
        self.writer.update_meta(id, &mut |meta| {
            let name_before = meta.custom_title.clone();
            book.join_into(meta, &places, false);
            is_renamed = meta.custom_title != name_before;
            Ok(())
        })?;
        if is_renamed && let Some(jobs) = self.jobs.upgrade() {
            jobs.rename_document(id)?;
        }
        self.take_out(id);
        Ok(())
    }
}
