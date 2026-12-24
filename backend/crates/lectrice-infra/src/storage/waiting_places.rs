use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use lectrice_domain::{AppResult, BackupBook, ErrorName, WaitingPlaces};
use serde::{Deserialize, Serialize};

use super::atomic_file::{remove_left_over, write_atomically};
use super::{damaged, read_optional, storage_failed};
use crate::sync::lock;

const SERVICE: &str = "waitingPlaces";
const FILE: &str = "waiting-places.json";
/// What was there before a file that can't be understood is written anew.
const DAMAGED_FILE: &str = "waiting-places.damaged.json";

/// `<data_dir>/waiting-places.json`, written atomically.
pub struct FsWaitingPlaces {
    path: PathBuf,
    /// Serializes read-modify-write.
    changing: Mutex<()>,
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    books: Vec<BackupBook>,
}

impl FsWaitingPlaces {
    pub fn new(data_dir: &Path) -> Self {
        Self { path: data_dir.join(FILE), changing: Mutex::new(()) }
    }

    /// `None` for a file that can't be understood.
    fn read(&self) -> AppResult<Option<Stored>> {
        let Some(bytes) = read_optional(&self.path)? else { return Ok(Some(Stored::default())) };
        let understood = serde_json::from_slice(&bytes);
        Ok(understood
            .inspect_err(|error| tracing::warn!(service = SERVICE, error = %damaged(ErrorName::StorageFailed, &self.path, error), "the places that wait for their PDF can't be read"))
            .ok())
    }

    /// What a write left behind when the app ended in the middle of it: it holds what waited, notes too. Needs the lock, so nobody is writing.
    fn remove_left_over(&self) {
        if let Some(data_dir) = self.path.parent() {
            remove_left_over(data_dir, Some(&self.path), Duration::ZERO);
        }
    }

    /// For whoever can still make something of it.
    fn put_aside(&self) -> Stored {
        let is_kept = fs::rename(&self.path, self.path.with_file_name(DAMAGED_FILE)).is_ok();
        tracing::warn!(service = SERVICE, is_kept, "the damaged list of places was put aside");
        Stored::default()
    }

    fn write(&self, stored: &Stored) -> AppResult<()> {
        if let Some(data_dir) = self.path.parent() {
            fs::create_dir_all(data_dir).map_err(|error| storage_failed("creating", data_dir, error))?;
        }
        let bytes = serde_json::to_vec(stored).map_err(|error| storage_failed("serializing", &self.path, error))?;
        write_atomically(&self.path, &bytes).map_err(|error| storage_failed("writing", &self.path, error))
    }
}

/// A file that can't be understood counts as empty, and must not keep imports and backups from working.
impl WaitingPlaces for FsWaitingPlaces {
    fn all(&self) -> AppResult<Vec<BackupBook>> {
        Ok(self.read()?.unwrap_or_default().books)
    }

    fn update(&self, change: &mut dyn FnMut(&mut Vec<BackupBook>)) -> AppResult<()> {
        let _guard = lock(&self.changing);
        self.remove_left_over();
        let mut stored = self.read()?.unwrap_or_else(|| self.put_aside());
        change(&mut stored.books);
        self.write(&stored)
    }

    fn forget_all(&self) -> AppResult<usize> {
        let _guard = lock(&self.changing);
        self.remove_left_over();
        let books = self.read()?.unwrap_or_default().books.len();
        for path in [self.path.clone(), self.path.with_file_name(DAMAGED_FILE)] {
            match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(storage_failed("deleting", &path, error)),
                _ => {}
            }
        }
        Ok(books)
    }
}
