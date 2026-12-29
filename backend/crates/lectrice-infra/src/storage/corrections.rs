use std::path::Path;
use std::sync::Mutex;

use lectrice_domain::{AppResult, CorrectionChoices, CorrectionStore};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::json_file::JsonFile;
use crate::sync::lock;

const SERVICE: &str = "corrections";
const FILE: &str = "corrections";

/// `<data_dir>/corrections.json`, written atomically and read once.
pub struct FsCorrectionStore {
    file: JsonFile,
    /// What the file says, as soon as it was read.
    known: Mutex<Option<CorrectionChoices>>,
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(flatten)]
    choices: CorrectionChoices,
    /// What a newer version keeps here, so that this one doesn't lose it.
    #[serde(flatten)]
    other: Map<String, Value>,
}

impl FsCorrectionStore {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::new(data_dir, FILE, SERVICE), known: Mutex::new(None) }
    }
}

impl CorrectionStore for FsCorrectionStore {
    fn choices(&self) -> CorrectionChoices {
        let mut known = lock(&self.known);
        if let Some(choices) = &*known {
            return choices.clone();
        }
        match self.file.read::<Stored>() {
            Ok(stored) => known.insert(stored.unwrap_or_default().choices).clone(),
            // Perhaps it can be read next time.
            Err(error) => {
                tracing::warn!(service = SERVICE, error = %error, "the choices can't be read, all corrections are on");
                CorrectionChoices::default()
            }
        }
    }

    fn update(&self, change: &mut dyn FnMut(&mut CorrectionChoices)) -> AppResult<CorrectionChoices> {
        let mut known = lock(&self.known);
        let mut stored: Stored = self.file.read_to_change()?;
        change(&mut stored.choices);
        self.file.write(&stored)?;
        Ok(known.insert(stored.choices).clone())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use lectrice_domain::BackupCorrections;

    use super::super::atomic_file::stops::{Stop, stop_at};
    use super::*;

    fn off(store: &FsCorrectionStore) -> Vec<String> {
        store.choices().for_backup().off
    }

    #[test]
    fn a_choice_is_kept_after_a_restart() {
        let data_dir = tempfile::tempdir().unwrap();
        let folder = data_dir.path().join("not there yet");
        let store = FsCorrectionStore::new(&folder);
        assert!(off(&store).is_empty());
        let switched = store.update(&mut |choices| choices.switch("money", false)).unwrap();
        assert_eq!((switched.for_backup().off, off(&store)), (vec!["money".to_string()], vec!["money".to_string()]));
        assert_eq!(off(&FsCorrectionStore::new(&folder)), ["money"]);
        assert_eq!(fs::read_to_string(folder.join("corrections.json")).unwrap(), r#"{"off":["money"]}"#);
    }

    #[test]
    fn what_a_newer_version_keeps_there_stays() {
        let data_dir = tempfile::tempdir().unwrap();
        let path = data_dir.path().join("corrections.json");
        fs::write(&path, r#"{"off":["of-tomorrow"],"own":[{"spoken":"Tied","written":"Tide"}]}"#).unwrap();
        FsCorrectionStore::new(data_dir.path()).update(&mut |choices| choices.switch("money", false)).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), r#"{"off":["of-tomorrow","money"],"own":[{"spoken":"Tied","written":"Tide"}]}"#);
    }

    #[test]
    fn a_damaged_file_counts_as_none_and_is_put_aside_by_the_next_choice() {
        let data_dir = tempfile::tempdir().unwrap();
        let file = |name: &str| data_dir.path().join(name);
        fs::write(file("corrections.json"), "{ damaged").unwrap();
        let store = FsCorrectionStore::new(data_dir.path());
        assert!(off(&store).is_empty());
        store.update(&mut |choices| choices.restore(&BackupCorrections { off: vec!["rulers".into()] })).unwrap();
        assert_eq!(off(&store), ["rulers"]);
        assert_eq!(fs::read_to_string(file("corrections.damaged.json")).unwrap(), "{ damaged");
    }

    #[test]
    fn a_choice_that_can_not_be_saved_does_not_count() {
        let data_dir = tempfile::tempdir().unwrap();
        let store = FsCorrectionStore::new(data_dir.path());
        store.update(&mut |choices| choices.switch("rulers", false)).unwrap();
        let failed = stop_at(0, Stop::Refused, || store.update(&mut |choices| choices.switch("money", false)));
        assert!(failed.is_some_and(|result| result.is_err()));
        assert_eq!((off(&store), off(&FsCorrectionStore::new(data_dir.path()))), (vec!["rulers".to_string()], vec!["rulers".to_string()]));
    }
}
