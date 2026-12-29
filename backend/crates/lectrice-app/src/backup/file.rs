//! The backup file: JSON a person can read, and that anyone can have written.

use lectrice_domain::backup::{MAX_BACKUP_BOOKS, bounded, checked_books};
use lectrice_domain::{AppError, AppResult, Backup, BackupApp, BackupBook, BackupSettings, ErrorName, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::value::{RawValue, to_raw_value};

const FORMAT: &str = "lectrice-backup";
const VERSION: u64 = 1;
/// Checked before anything is read, and never passed when a backup is made. A shell looks at it before it loads the file.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u64,
}

/// The books stay text at first, so that a bad one costs only itself.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Content {
    created_at: Timestamp,
    app: BackupApp,
    #[serde(default)]
    settings: BackupSettings,
    #[serde(deserialize_with = "bounded::<_, _, MAX_BACKUP_BOOKS>")]
    books: Vec<Box<RawValue>>,
}

#[derive(Serialize)]
struct File<'a> {
    format: &'a str,
    version: u64,
    #[serde(flatten)]
    content: Content,
}

/// A backup as far as it can be believed.
pub(super) struct ReadBackup {
    pub backup: Backup,
    /// Books that say something that can't be, or come twice.
    pub books_skipped: usize,
}

/// `now`: nothing in the file can be later.
pub(super) fn read(bytes: &[u8], now: Timestamp) -> AppResult<ReadBackup> {
    if bytes.len() > MAX_BYTES {
        return Err(invalid(format!("{} bytes, limit {MAX_BYTES}", bytes.len())));
    }
    let json = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes);
    // Alone first: the rest of a newer file may look different.
    let header: Header = serde_json::from_slice(json).map_err(|error| unreadable(&error))?;
    if header.format != FORMAT || header.version == 0 {
        return Err(invalid("another format".into()));
    }
    if header.version > VERSION {
        return Err(AppError::new(ErrorName::BackupTooNew).with_detail(format!("version {}", header.version)));
    }
    let Content { created_at, app, settings, books } = serde_json::from_slice(json).map_err(|error| unreadable(&error))?;
    let created_at = created_at.min(now);
    let (books, books_skipped) = checked_books(books.iter().map(|book| serde_json::from_str::<BackupBook>(book.get()).ok()), created_at);
    Ok(ReadBackup { backup: Backup { created_at, app: app.checked(), settings: settings.checked(), books }, books_skipped })
}

pub(super) struct WrittenBackup {
    pub bytes: Vec<u8>,
    /// For each book whether it is in the file.
    pub is_in: Vec<bool>,
}

/// A book is left out when the file would get too large with it to be read again; smaller ones after it still have their chance. The settings
/// come first, and they can be large, too.
pub(super) fn write(backup: &Backup) -> AppResult<WrittenBackup> {
    let failed = |error| AppError::new(ErrorName::Internal).with_detail("cannot write a backup").with_source(error);
    let content = Content { created_at: backup.created_at, app: backup.app.clone(), settings: backup.settings.clone(), books: Vec::new() };
    let mut file = File { format: FORMAT, version: VERSION, content };
    let mut room = MAX_BYTES.saturating_sub(serde_json::to_vec(&file).map_err(failed)?.len());
    let books = &mut file.content.books;
    let mut is_in = Vec::with_capacity(backup.books.len());
    for book in &backup.books {
        let book = to_raw_value(book).map_err(failed)?;
        let left = room.checked_sub(book.get().len() + 1).filter(|_| books.len() < MAX_BACKUP_BOOKS);
        is_in.push(left.is_some());
        if let Some(left) = left {
            room = left;
            books.push(book);
        }
    }
    Ok(WrittenBackup { bytes: serde_json::to_vec(&file).map_err(failed)?, is_in })
}

fn invalid(detail: String) -> AppError {
    AppError::new(ErrorName::BackupInvalid).with_detail(detail)
}

/// Where the mistake is, but not what is there: the parser quotes it.
fn unreadable(error: &serde_json::Error) -> AppError {
    invalid(format!("{:?} error at line {}, column {}", error.classify(), error.line(), error.column()))
}
