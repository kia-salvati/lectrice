//! "Words from Lectrice": the list of corrections that comes with the app. People see it, learn from it and can switch each entry off.
//! An id never changes and never comes back for something else, because saved choices, backups and unfinished audiobooks hold it.

use serde::Serialize;

use super::corrections::CorrectionChoices;
use super::{Edit, rules};

pub(super) struct Entry {
    pub(super) id: &'static str,
    name: &'static str,
    explanation: &'static str,
    /// What is written, and what is said.
    examples: &'static [(&'static str, &'static str)],
    finds: Finds,
}

enum Finds {
    /// Exactly what the examples say.
    Words,
    Rule(fn(&str) -> Vec<Edit>),
}

const ENTRIES: [Entry; 9] = [
    Entry {
        id: "titles",
        name: "Titles before a name",
        explanation: "Mr., Mrs., Ms., Dr. and Prof. are read in full, without a stop after the dot.",
        examples: &[("Dr. Smith", "Doctor Smith"), ("Mr. Brown", "Mister Brown")],
        finds: Finds::Rule(rules::titles),
    },
    Entry {
        id: "rulers",
        name: "Kings, queens and popes",
        explanation: "The Roman numeral after a ruler’s name is read as “the Eighth”.",
        examples: &[("Henry VIII", "Henry the Eighth"), ("Elizabeth II", "Elizabeth the Second")],
        finds: Finds::Rule(rules::rulers),
    },
    Entry {
        id: "chapters",
        name: "Numbered chapters and parts",
        explanation: "A Roman numeral after a word like Chapter, Part or World War is read as a number.",
        examples: &[("Chapter IV", "Chapter 4"), ("World War I", "World War One")],
        finds: Finds::Rule(rules::chapters),
    },
    Entry {
        id: "money",
        name: "Amounts of money",
        explanation: "The currency is read after the number, as people say it.",
        examples: &[("$3.5 million", "3.5 million dollars"), ("£19.99", "19 pounds and 99 pence")],
        finds: Finds::Rule(rules::money),
    },
    Entry {
        id: "saints-and-streets",
        name: "Saints and streets",
        explanation: "St. is read as Saint before a name and as Street after one.",
        examples: &[("St. Paul", "Saint Paul"), ("Baker St., London", "Baker Street, London")],
        finds: Finds::Rule(rules::saints_and_streets),
    },
    Entry {
        id: "before-numbers",
        name: "Short forms before a number",
        explanation: "No., Fig., Vol. and p. are read in full when a number follows.",
        examples: &[("See No. 5", "See Number 5"), ("Fig. 3", "Figure 3")],
        finds: Finds::Rule(rules::before_numbers),
    },
    Entry {
        id: "comparisons",
        name: "Less than and greater than",
        explanation: "The signs < and > are read between numbers and single letters. In menus and code they stay silent.",
        examples: &[("n < 10", "n less than 10"), ("a > b", "a greater than b")],
        finds: Finds::Rule(rules::comparisons),
    },
    Entry {
        id: "versus",
        name: "Versus",
        explanation: "The short form is read as the whole word.",
        examples: &[("vs.", "versus"), ("vs", "versus")],
        finds: Finds::Words,
    },
    Entry {
        id: "approximately",
        name: "Approximately",
        explanation: "The short form is read as the whole word.",
        examples: &[("approx.", "approximately")],
        finds: Finds::Words,
    },
];

pub(super) fn entries() -> impl Iterator<Item = &'static Entry> {
    ENTRIES.iter()
}

impl Entry {
    pub(super) fn edits(&self, text: &str) -> Vec<Edit> {
        match self.finds {
            Finds::Rule(rule) => rule(text),
            Finds::Words => self.examples.iter().flat_map(|(written, spoken)| rules::word(text, written, spoken)).collect(),
        }
    }

    fn shown(&self, choices: &CorrectionChoices) -> CorrectionEntry {
        CorrectionEntry {
            id: self.id.to_string(),
            kind: match self.finds {
                Finds::Words => CorrectionKind::Word,
                Finds::Rule(_) => CorrectionKind::Rule,
            },
            name: self.name.to_string(),
            explanation: self.explanation.to_string(),
            examples: self.examples.iter().map(|(written, spoken)| CorrectionExample { written: written.to_string(), spoken: spoken.to_string() }).collect(),
            on: choices.is_on(self.id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CorrectionKind {
    /// A pattern; the examples show one or two of its cases.
    Rule,
    /// Exactly the words of its examples.
    Word,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CorrectionExample {
    pub written: String,
    pub spoken: String,
}

/// An entry as people see it, in plain words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CorrectionEntry {
    pub id: String,
    pub kind: CorrectionKind,
    pub name: String,
    pub explanation: String,
    pub examples: Vec<CorrectionExample>,
    pub on: bool,
}

/// In the order to show.
pub fn correction_entries(choices: &CorrectionChoices) -> Vec<CorrectionEntry> {
    ENTRIES.iter().map(|entry| entry.shown(choices)).collect()
}

/// `None` for an id that isn't in the list.
pub fn correction_entry(id: &str, choices: &CorrectionChoices) -> Option<CorrectionEntry> {
    ENTRIES.iter().find(|entry| entry.id == id).map(|entry| entry.shown(choices))
}
