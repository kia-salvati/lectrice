use std::collections::HashSet;
use std::sync::Arc;

use lectrice_domain::{
    AppError, AppResult, BackupBook, BackupSettings, Clock, CorrectionStore, DocumentId, DocumentReader, DocumentWriter, ErrorName, Joined, NotesDropped,
    PlaceFinder, WaitingPlaces, add_waiting,
};
use serde::Serialize;
use tracing::{info, warn};

use super::file;
use crate::documents::Openings;
use crate::exports::ExportJobs;
use crate::{RequestContext, UseCase};

#[derive(Clone)]
pub struct RestoreBackupArgs {
    pub bytes: Vec<u8>,
    /// Whether the settings are wanted, too: the report brings them, for the shell to use. The corrections are in use by then.
    pub with_settings: bool,
    /// The books in use, the one that is heard and the one that is shown: their places aren't changed under the reader.
    pub open_books: Vec<DocumentId>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub books_updated: usize,
    /// Books that had everything the backup knows.
    pub books_unchanged: usize,
    /// Books that get their place, bookmarks and name when their PDF is added.
    pub books_waiting: usize,
    /// Books that would wait, too, but there is only room for so many. Nothing that waited before made room for others.
    pub books_left_out: usize,
    /// Books that aren't here and for which the backup holds no place, bookmark or name.
    pub books_with_nothing: usize,
    /// Entries of the file that can't be believed.
    pub books_skipped: usize,
    /// Books that couldn't be read or written. They are as they were.
    pub books_failed: usize,
    /// Bookmarks a book had no room for, or for which there is none among the books that wait.
    pub bookmarks_left_out: usize,
    /// Notes for which there is no room among the books that wait. Their bookmarks are kept.
    pub notes_left_out: usize,
    /// Notes that were here, or waited here, and gave way to a different one of the backup that was changed later at the same bookmark.
    pub notes_replaced: usize,
    /// Notes of the backup that gave way to a different one here.
    pub notes_not_used: usize,
    /// For one of the open books the backup has a newer place.
    pub open_book_kept_place: bool,
    /// `None` when they weren't asked for.
    pub settings: Option<BackupSettings>,
}

pub struct RestoreBackupDeps {
    pub reader: Arc<dyn DocumentReader>,
    pub writer: Arc<dyn DocumentWriter>,
    pub waiting: Arc<dyn WaitingPlaces>,
    pub corrections: Arc<dyn CorrectionStore>,
    pub openings: Arc<Openings>,
    pub jobs: Arc<ExportJobs>,
    pub clock: Arc<dyn Clock>,
}

/// Joins a backup with the library. The whole file is read and checked before anything is written; each book is then changed in one step
/// or not at all. What is replaced is only a place that is older, and an older note at the same bookmark, which is counted. Restoring twice is the same as once, so one that was cut short can be repeated.
pub struct RestoreBackup {
    deps: RestoreBackupDeps,
}

impl RestoreReport {
    fn count_dropped(&mut self, dropped: NotesDropped) {
        self.notes_replaced += dropped.from_here;
        self.notes_not_used += dropped.from_backup;
    }
}

impl RestoreBackup {
    pub fn new(deps: RestoreBackupDeps) -> Self {
        Self { deps }
    }

    /// What it came to and whether anything changed. `None` when the book isn't here.
    fn join(&self, ctx: &RequestContext, book: &BackupBook, is_open: bool) -> AppResult<Option<(Joined, bool)>> {
        // An import or an update of the book ends first, so the text stays the one that the places are looked up in.
        let _opening = self.deps.openings.enter(&book.id, &ctx.cancellation)?;
        let Some(before) = self.deps.reader.find_meta(&book.id)? else { return Ok(None) };
        if !book.has_content() {
            return Ok(Some((Joined::default(), false)));
        }
        let document = self.deps.reader.find_shared(&book.id)?;
        let document = document.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound).with_detail("removed just now"))?;
        let places = PlaceFinder::new(&document);
        let mut trial = before.clone();
        let mut joined = book.join_into(&mut trial, &places, is_open);
        if trial == before {
            return Ok(Some((joined, false)));
        }
        self.deps.writer.update_meta(&book.id, &mut |meta| {
            joined = book.join_into(meta, &places, is_open);
            Ok(())
        })?;
        if trial.custom_title != before.custom_title {
            self.deps.jobs.rename_document(&book.id)?;
        }
        Ok(Some((joined, true)))
    }
}

impl UseCase for RestoreBackup {
    const NAME: &'static str = "RestoreBackup";
    type Args = RestoreBackupArgs;
    type Output = RestoreReport;

    fn run(&self, ctx: &RequestContext, args: RestoreBackupArgs) -> AppResult<RestoreReport> {
        info!(service = Self::NAME, request_id = %ctx.request_id, bytes = args.bytes.len(), with_settings = args.with_settings, "restoring backup");
        let file::ReadBackup { backup, books_skipped } = file::read(&args.bytes, self.deps.clock.now())?;
        let mut report = RestoreReport { books_skipped, settings: args.with_settings.then_some(backup.settings), ..RestoreReport::default() };
        if let Some(corrections) = report.settings.as_ref().and_then(|settings| settings.corrections.as_ref()) {
            self.deps.corrections.update(&mut |choices| choices.restore(corrections))?;
        }

        // They wait before the books that are here are looked at: a PDF that is added meanwhile finds its places in one way or the other.
        let mut missing = Vec::new();
        for book in backup.books.iter().filter(|book| book.has_content()) {
            // One that can't be read is here, and its join below will fail.
            if matches!(self.deps.reader.find_meta(&book.id), Ok(None)) {
                missing.push(book.clone());
            }
        }
        let mut waiting_now = HashSet::new();
        if !missing.is_empty() {
            self.deps.waiting.update(&mut |waiting| {
                let left_out = add_waiting(waiting, missing.iter().cloned());
                (report.bookmarks_left_out, report.notes_left_out) = (left_out.bookmarks, left_out.notes);
                report.count_dropped(left_out.notes_dropped);
                waiting_now = waiting.iter().map(|book| book.id.clone()).collect();
            })?;
        }

        let mut arrived = HashSet::new();
        for book in &backup.books {
            ctx.cancellation.check()?;
            match self.join(ctx, book, args.open_books.contains(&book.id)) {
                Ok(Some((joined, is_changed))) => {
                    arrived.insert(book.id.clone());
                    *(if is_changed { &mut report.books_updated } else { &mut report.books_unchanged }) += 1;
                    report.bookmarks_left_out += joined.bookmarks_left_out;
                    report.count_dropped(joined.notes_dropped);
                    report.open_book_kept_place |= joined.kept_place;
                }
                Ok(None) if !book.has_content() => report.books_with_nothing += 1,
                Ok(None) if waiting_now.contains(&book.id) => report.books_waiting += 1,
                Ok(None) => report.books_left_out += 1,
                Err(error) => {
                    ctx.cancellation.check()?;
                    warn!(service = Self::NAME, doc_id = %book.id, error = %error, "a book could not be restored and stays as it was");
                    report.books_failed += 1;
                }
            }
        }
        if missing.iter().any(|book| arrived.contains(&book.id)) {
            self.deps.waiting.update(&mut |waiting| waiting.retain(|book| !arrived.contains(&book.id)))?;
        }
        info!(
            service = Self::NAME,
            updated = report.books_updated,
            unchanged = report.books_unchanged,
            waiting = report.books_waiting,
            left_out = report.books_left_out,
            with_nothing = report.books_with_nothing,
            skipped = report.books_skipped,
            failed = report.books_failed,
            bookmarks_left_out = report.bookmarks_left_out,
            notes_left_out = report.notes_left_out,
            notes_replaced = report.notes_replaced,
            notes_not_used = report.notes_not_used,
            open_book_kept_place = report.open_book_kept_place,
            "backup restored"
        );
        Ok(report)
    }
}
