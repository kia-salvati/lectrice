//! The text of a book, `document.json`, and its bookkeeping, `meta.json`, change together: places and notes stand at numbers of sentences,
//! and those belong to one text. Two files can't be replaced in one step, so a new text waits beside the old one until a `meta.json` names
//! it. That one write decides: whatever ends the app before or after it, the places fit the text.

use std::path::{Path, PathBuf};

use lectrice_domain::AppResult;

use super::atomic_file::{remove_file, rename, sync_directory, write_atomically};
use super::{hash_of, read_optional, storage_failed};

pub(super) const DOCUMENT_FILE: &str = "document.json";
/// Only there while a book is saved, or when that was cut short.
pub(super) const NEXT_DOCUMENT_FILE: &str = "document.next.json";

/// The text in a book's folder. `next` is always what the `meta.json` there says: the hash of the text that it belongs to, for as long as
/// that is waiting. Everything but [`Self::read`] needs the lock of the library.
pub(super) struct BookText<'a> {
    directory: &'a Path,
    path: PathBuf,
    next_path: PathBuf,
}

impl<'a> BookText<'a> {
    pub fn in_folder(directory: &'a Path) -> Self {
        Self { directory, path: directory.join(DOCUMENT_FILE), next_path: directory.join(NEXT_DOCUMENT_FILE) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The text that belongs to the bookkeeping.
    pub fn read(&self, next: Option<&str>) -> AppResult<Option<Vec<u8>>> {
        let waiting = if next.is_some() { read_optional(&self.next_path)? } else { None };
        match waiting.filter(|text| Some(hash_of(text).as_str()) == next) {
            Some(text) => Ok(Some(text)),
            // It has taken its place by now.
            None => read_optional(&self.path),
        }
    }

    /// Puts a text beside the one that is there and returns its hash, for `meta.json` to name.
    pub fn write_next(&self, text: &[u8]) -> AppResult<String> {
        write_atomically(&self.next_path, text).map_err(|error| storage_failed("writing", &self.next_path, error))?;
        sync_directory(self.directory);
        Ok(hash_of(text))
    }

    /// Lets the waiting text take its place; one that isn't named, because its saving was cut short, is deleted. After an error it goes on
    /// waiting, and counts all the same.
    pub fn settle(&self, next: Option<&str>) -> AppResult<()> {
        let Some(waiting) = read_optional(&self.next_path)? else { return Ok(()) };
        if Some(hash_of(&waiting).as_str()) == next {
            sync_directory(self.directory);
            return rename(&self.next_path, &self.path).map_err(|error| storage_failed("renaming", &self.next_path, error));
        }
        // One that stays behind is only never read.
        let _ = remove_file(&self.next_path);
        Ok(())
    }
}
