//! Places, bookmarks, book names and settings in one file, for another device or a new start: `MakeBackup`, `InspectBackup`,
//! `RestoreBackup`. No PDFs and no text of books. They work without a speech engine.

mod file;
mod inspect;
mod make;
mod restore;
#[cfg(test)]
mod tests;
mod waiting;

pub use file::MAX_BYTES as MAX_BACKUP_BYTES;
pub use inspect::{BackupSummary, InspectBackup};
pub use make::{MadeBackup, MakeBackup, MakeBackupArgs};
pub use restore::{RestoreBackup, RestoreBackupArgs, RestoreBackupDeps, RestoreReport};
pub use waiting::{CountWaitingPlaces, ForgetWaitingPlaces};
