use std::sync::Arc;

use lectrice_domain::{AppResult, BackupDevice, Clock, DocumentReader, Timestamp};
use serde::Serialize;
use tracing::{info, warn};

use super::file;
use crate::{RequestContext, UseCase};

/// What to show before anything is restored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummary {
    pub created_at: Timestamp,
    pub device: BackupDevice,
    pub books_here: usize,
    /// Books that would wait for their PDF, as far as there is room ([`super::RestoreReport`] says for how many there wasn't).
    pub books_missing: usize,
    /// Books that aren't here and have no place, bookmark or name of their own: a restore does nothing with them.
    pub books_with_nothing: usize,
    /// Entries of the file that can't be believed.
    pub books_skipped: usize,
    pub has_settings: bool,
}

/// Reads a backup and changes nothing. `BackupInvalid` and `BackupTooNew` say why it can't be used.
pub struct InspectBackup {
    reader: Arc<dyn DocumentReader>,
    clock: Arc<dyn Clock>,
}

impl InspectBackup {
    pub fn new(reader: Arc<dyn DocumentReader>, clock: Arc<dyn Clock>) -> Self {
        Self { reader, clock }
    }
}

impl UseCase for InspectBackup {
    const NAME: &'static str = "InspectBackup";
    type Args = Vec<u8>;
    type Output = BackupSummary;

    fn run(&self, ctx: &RequestContext, bytes: Vec<u8>) -> AppResult<BackupSummary> {
        info!(service = Self::NAME, request_id = %ctx.request_id, bytes = bytes.len(), "reading backup");
        let file::ReadBackup { backup, books_skipped } = file::read(&bytes, self.clock.now())?;
        let (mut books_here, mut books_missing, mut books_with_nothing) = (0, 0, 0);
        for book in &backup.books {
            match self.reader.find_meta(&book.id) {
                Ok(None) if book.has_content() => books_missing += 1,
                Ok(None) => books_with_nothing += 1,
                Ok(Some(_)) => books_here += 1,
                // One that can't be read is here, too; the restore will say that it failed.
                Err(error) => {
                    warn!(service = Self::NAME, doc_id = %book.id, error = %error, "a book of the backup is here and can't be read");
                    books_here += 1;
                }
            }
        }
        info!(service = Self::NAME, books_here, books_missing, books_with_nothing, books_skipped, "backup read");
        Ok(BackupSummary {
            created_at: backup.created_at,
            device: backup.app.kind,
            books_here,
            books_missing,
            books_with_nothing,
            books_skipped,
            has_settings: backup.settings != Default::default(),
        })
    }
}
