//! Renaming books, removing them (soft remove, restore, purge) and the storage numbers: `RenameDocument`, `RemoveDocument`,
//! `RestoreDocument`,
//! `PurgeRemovedDocuments`, `DeleteUnfinishedImports`, `ClearDocumentAudio`, `GetStorageUsage`, `ClearAudioCache`. They work without a speech
//! engine.

mod remove;
mod rename;
mod storage;
#[cfg(test)]
mod tests;

pub use remove::{ClearDocumentAudio, DeleteUnfinishedImports, PurgeRemovedDocuments, PurgeRemovedDocumentsArgs, PurgeReport, RemoveDocument, RestoreDocument};
pub use rename::{RenameDocument, RenameDocumentArgs};
pub use storage::{ClearAudioCache, DocumentUsage, GetStorageUsage, StorageUsage};
