use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use lectrice_domain::{AppResult, ErrorName};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::atomic_file::{remove_left_over, write_atomically};
use super::{damaged, read_optional, storage_failed};

const EXTENSION: &str = "json";
/// What was there before a file that can't be understood is written anew.
const DAMAGED_EXTENSION: &str = "damaged.json";

/// One small file of the data folder. Whoever changes it takes care that nobody else does at the same time.
pub(super) struct JsonFile {
    path: PathBuf,
    /// Whose file it is, for the log.
    service: &'static str,
}

impl JsonFile {
    /// `<data_dir>/<name>.json`
    pub fn new(data_dir: &Path, name: &str, service: &'static str) -> Self {
        Self { path: data_dir.join(name).with_extension(EXTENSION), service }
    }

    pub fn paths(&self) -> [PathBuf; 2] {
        [self.path.clone(), self.path.with_extension(DAMAGED_EXTENSION)]
    }

    /// `None` for a file that can't be understood; one that isn't there is the default.
    pub fn read<T: Default + DeserializeOwned>(&self) -> AppResult<Option<T>> {
        let Some(bytes) = read_optional(&self.path)? else { return Ok(Some(T::default())) };
        let understood = serde_json::from_slice(&bytes);
        Ok(understood
            .inspect_err(
                |error| tracing::warn!(service = self.service, error = %damaged(ErrorName::StorageFailed, &self.path, error), "a file can't be understood"),
            )
            .ok())
    }

    /// As [`Self::read`], for whoever writes the file next: a damaged one is kept beside it, for whoever can still make something of it.
    pub fn read_to_change<T: Default + DeserializeOwned>(&self) -> AppResult<T> {
        self.remove_left_over();
        Ok(self.read()?.unwrap_or_else(|| {
            let is_kept = fs::rename(&self.path, self.path.with_extension(DAMAGED_EXTENSION)).is_ok();
            tracing::warn!(service = self.service, is_kept, "a damaged file was put aside");
            T::default()
        }))
    }

    /// What a write left behind when the app ended in the middle of it. Nobody may be writing.
    pub fn remove_left_over(&self) {
        if let Some(data_dir) = self.path.parent() {
            remove_left_over(data_dir, Some(&self.path), Duration::ZERO);
        }
    }

    pub fn write(&self, content: &impl Serialize) -> AppResult<()> {
        if let Some(data_dir) = self.path.parent() {
            fs::create_dir_all(data_dir).map_err(|error| storage_failed("creating", data_dir, error))?;
        }
        let bytes = serde_json::to_vec(content).map_err(|error| storage_failed("serializing", &self.path, error))?;
        write_atomically(&self.path, &bytes).map_err(|error| storage_failed("writing", &self.path, error))
    }
}
