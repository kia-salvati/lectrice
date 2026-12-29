use std::fs;
use std::io;
use std::path::Path;
use std::sync::Mutex;

use lectrice_domain::{AppResult, BackupBook, WaitingPlaces};
use serde::{Deserialize, Serialize};

use super::json_file::JsonFile;
use super::storage_failed;
use crate::sync::lock;

const SERVICE: &str = "waitingPlaces";
const FILE: &str = "waiting-places";

/// `<data_dir>/waiting-places.json`, written atomically.
pub struct FsWaitingPlaces {
    file: JsonFile,
    /// Serializes read-modify-write.
    changing: Mutex<()>,
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    books: Vec<BackupBook>,
}

impl FsWaitingPlaces {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::new(data_dir, FILE, SERVICE), changing: Mutex::new(()) }
    }

    fn read(&self) -> AppResult<Stored> {
        Ok(self.file.read()?.unwrap_or_default())
    }
}

/// A file that can't be understood counts as empty, and must not keep imports and backups from working.
impl WaitingPlaces for FsWaitingPlaces {
    fn all(&self) -> AppResult<Vec<BackupBook>> {
        Ok(self.read()?.books)
    }

    fn update(&self, change: &mut dyn FnMut(&mut Vec<BackupBook>)) -> AppResult<()> {
        let _guard = lock(&self.changing);
        let mut stored: Stored = self.file.read_to_change()?;
        change(&mut stored.books);
        self.file.write(&stored)
    }

    fn forget_all(&self) -> AppResult<usize> {
        let _guard = lock(&self.changing);
        self.file.remove_left_over();
        let books = self.read()?.books.len();
        for path in self.file.paths() {
            match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(storage_failed("deleting", &path, error)),
                _ => {}
            }
        }
        Ok(books)
    }
}
