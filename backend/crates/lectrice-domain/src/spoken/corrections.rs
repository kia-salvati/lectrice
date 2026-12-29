use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use super::Edit;
use super::entries::{Entry, entries};
use crate::audiobook::is_plain_id;
use crate::backup_settings::BackupCorrections;

/// Many times what the app comes with.
pub(crate) const MAX_IDS: usize = 1_000;

/// What the person changed in the list that comes with the app, as it is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CorrectionChoices {
    /// The ids of the entries that are switched off. Also ids that this version doesn't have: another version may.
    off: Vec<String>,
}

impl CorrectionChoices {
    pub fn is_on(&self, id: &str) -> bool {
        !self.off.iter().any(|off| off == id)
    }

    pub fn switch(&mut self, id: &str, on: bool) {
        self.off.retain(|off| off != id);
        if !on {
            self.off.push(id.to_string());
        }
    }

    pub fn for_backup(&self) -> BackupCorrections {
        BackupCorrections { off: checked_ids(self.off.clone()) }
    }

    /// As it was on the device of the backup.
    pub fn restore(&mut self, backup: &BackupCorrections) {
        self.off = checked_ids(backup.off.clone());
    }
}

/// Ids that can be ones, each once.
pub(crate) fn checked_ids(ids: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    ids.into_iter().filter(|id| is_plain_id(id) && seen.insert(id.clone())).take(MAX_IDS).collect()
}

/// The entries that are in use, fixed for as long as something is made with them: an audiobook keeps those it was started with. As saved it
/// is `{ "on": [ids] }`. The default has none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Corrections {
    /// Also ids that this version doesn't have, for the version that started it.
    on: Vec<String>,
}

impl Corrections {
    pub fn chosen(choices: &CorrectionChoices) -> Self {
        Self { on: entries().map(|entry| entry.id).filter(|id| choices.is_on(id)).map(str::to_string).collect() }
    }

    fn in_use(&self) -> impl Iterator<Item = &'static Entry> {
        entries().filter(|entry| self.on.iter().any(|on| on == entry.id))
    }

    /// All entries look at the same text, and where two have something to say the first in the list wins. So no entry changes what
    /// another one has written.
    pub(super) fn edits(&self, text: &str) -> Vec<Edit> {
        let mut edits: BTreeMap<usize, Edit> = BTreeMap::new();
        for edit in self.in_use().flat_map(|entry| entry.edits(text)) {
            let before = edits.range(..edit.range.end).next_back();
            if before.is_none_or(|(_, before)| before.range.end <= edit.range.start) {
                edits.insert(edit.range.start, edit);
            }
        }
        edits.into_values().collect()
    }
}
