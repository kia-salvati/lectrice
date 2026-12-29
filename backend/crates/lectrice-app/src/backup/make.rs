use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use lectrice_domain::{
    AppResult, Backup, BackupApp, BackupBook, BackupSettings, Clock, CorrectionStore, DocumentId, DocumentReader, DocumentSummary, ListOptions, WaitingPlaces,
};
use tracing::{info, warn};

use super::file::{self, WrittenBackup};
use crate::documents::Openings;
use crate::{RequestContext, UseCase};

#[derive(Debug, Clone)]
pub struct MakeBackupArgs {
    pub app: BackupApp,
    /// The shell's own; what it doesn't have is `None`. The corrections aren't the shell's: whatever stands there, the backup gets the
    /// choices that are kept here.
    pub settings: BackupSettings,
    /// A backup made here before, for a shell that makes one again and again: only the text of books with a new place is read then.
    pub previous: Option<Vec<u8>>,
}

pub struct MadeBackup {
    /// The whole file, for the place the person chose. It says which books they read and what they noted, so it is nobody else's to see.
    pub bytes: Vec<u8>,
    /// Books that are here and in the file.
    pub books: usize,
    /// Books that are here and not in the file: they can't be read, or the file had no room for them.
    pub books_left_out: usize,
    /// The same for books that wait for their PDF.
    pub waiting_left_out: usize,
}

/// Every book in the library, and the places that still wait for their PDF: a chain of devices loses nothing. Removed books are left out.
pub struct MakeBackup {
    reader: Arc<dyn DocumentReader>,
    waiting: Arc<dyn WaitingPlaces>,
    corrections: Arc<dyn CorrectionStore>,
    openings: Arc<Openings>,
    clock: Arc<dyn Clock>,
}

impl MakeBackup {
    pub fn new(
        reader: Arc<dyn DocumentReader>,
        waiting: Arc<dyn WaitingPlaces>,
        corrections: Arc<dyn CorrectionStore>,
        openings: Arc<Openings>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { reader, waiting, corrections, openings, clock }
    }

    /// The most recently opened first. A book that is opened meanwhile moves to the front, so one can come twice.
    fn listed(&self) -> AppResult<Vec<DocumentSummary>> {
        let mut seen = HashSet::new();
        let mut books = Vec::new();
        loop {
            let page = self.reader.list_recent(ListOptions { limit: Some(ListOptions::MAX_LIMIT), offset: Some(seen.len()) })?;
            let before = seen.len();
            books.extend(page.items.into_iter().filter(|book| seen.insert(book.id.clone())));
            if seen.len() == before || seen.len() >= page.total {
                return Ok(books);
            }
        }
    }

    fn book(&self, ctx: &RequestContext, id: &DocumentId, known: Option<&BackupBook>) -> AppResult<Option<BackupBook>> {
        // While a book is cleaned again, its text and its places don't belong together.
        let _opening = self.openings.enter(id, &ctx.cancellation)?;
        let (Some(summary), Some(meta)) = (self.reader.find_summary(id)?, self.reader.find_meta(id)?) else { return Ok(None) };
        let title = meta.shown_title(&summary.pdf_title).to_string();
        if let Some(book) = known.and_then(|known| BackupBook::from_known(known, title.clone(), &meta, summary.cleaner_version)) {
            return Ok(Some(book));
        }
        let needs_text = meta.last_sentence_id.is_some() || !meta.bookmarks.is_empty();
        let document = if needs_text { self.reader.find_shared(id)? } else { None };
        Ok(Some(BackupBook::new(summary.id, title, &meta, document.as_deref())))
    }
}

impl UseCase for MakeBackup {
    const NAME: &'static str = "MakeBackup";
    type Args = MakeBackupArgs;
    type Output = MadeBackup;

    fn run(&self, ctx: &RequestContext, args: MakeBackupArgs) -> AppResult<MadeBackup> {
        info!(service = Self::NAME, request_id = %ctx.request_id, "making backup");
        let now = self.clock.now();
        // One that can't be read only costs the time it would have saved.
        let known = args.previous.and_then(|bytes| file::read(&bytes, now).ok()).map_or_else(Vec::new, |read| read.backup.books);
        let known: HashMap<DocumentId, BackupBook> = known.into_iter().map(|book| (book.id.clone(), book)).collect();
        let mut unreadable = self.reader.list_damaged()?.len();
        let mut books = Vec::new();
        for DocumentSummary { id, .. } in self.listed()? {
            match self.book(ctx, &id, known.get(&id)) {
                Ok(book) => books.extend(book),
                Err(error) => {
                    ctx.cancellation.check()?;
                    unreadable += 1;
                    warn!(service = Self::NAME, doc_id = %id, error = %error, "a book that can't be read is left out of the backup");
                }
            }
        }
        let here = books.len();
        let ids: HashSet<DocumentId> = books.iter().map(|book| book.id.clone()).collect();
        books.extend(self.waiting.all()?.into_iter().filter(|book| !ids.contains(&book.id)));

        let settings = BackupSettings { corrections: Some(self.corrections.choices().for_backup()), ..args.settings.checked() };
        let backup = Backup { created_at: self.clock.now(), app: args.app, settings, books };
        let WrittenBackup { bytes, is_in } = file::write(&backup)?;
        let (is_in_here, is_in_waiting) = is_in.split_at(here);
        let count = |are_in: &[bool], wanted| are_in.iter().filter(|&&is_in| is_in == wanted).count();
        let books = count(is_in_here, true);
        let books_left_out = unreadable + count(is_in_here, false);
        let (waiting, waiting_left_out) = (count(is_in_waiting, true), count(is_in_waiting, false));
        info!(service = Self::NAME, books, books_left_out, unreadable, waiting, waiting_left_out, bytes = bytes.len(), "backup made");
        Ok(MadeBackup { bytes, books, books_left_out, waiting_left_out })
    }
}
