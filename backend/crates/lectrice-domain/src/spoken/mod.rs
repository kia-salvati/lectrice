//! From a sentence of the book to the words the voice gets. What is shown never changes, and search, places, the map of an audiobook and
//! "time left" go on using the text of the book ([`Sentence::spoken_text`]). Everybody who has speech made asks here for its words, so a
//! sentence is said alike in the player, in an audiobook and by a helper computer.

mod corrections;
mod entries;
mod pieces;
mod rules;

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

pub use corrections::{CorrectionChoices, Corrections};
pub(crate) use corrections::{MAX_IDS, checked_ids};
pub use entries::{CorrectionEntry, CorrectionExample, CorrectionKind, correction_entries, correction_entry};
pub use pieces::SpokenPiece;

use crate::document::Sentence;
use crate::ids::SentenceId;

/// Other words for a part of a text.
#[derive(Clone, PartialEq, Eq)]
struct Edit {
    /// In bytes, never empty.
    range: Range<usize>,
    spoken: String,
}

/// The words of a sentence as the voice gets them.
#[derive(Clone)]
pub struct SpokenForm<'a> {
    sentence: &'a Sentence,
    /// In order; none has a part of another.
    edits: Vec<Edit>,
    text: Cow<'a, str>,
}

pub fn spoken_form<'a>(sentence: &'a Sentence, corrections: &Corrections) -> SpokenForm<'a> {
    let plain = sentence.spoken_text();
    let edits = corrections.edits(plain);
    let text = if edits.is_empty() { Cow::Borrowed(plain) } else { Cow::Owned(edited(plain, &edits)) };
    SpokenForm { sentence, edits, text }
}

impl SpokenForm<'_> {
    pub fn sentence_id(&self) -> SentenceId {
        self.sentence.id
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where every part of [`Self::text`] comes from in the shown sentence.
    pub fn pieces(&self) -> Vec<SpokenPiece> {
        pieces::pieces_of(&self.sentence.text, self.sentence.spoken_text(), &self.edits)
    }

    /// A name for the words, when corrections changed them.
    pub fn correction(&self) -> Option<SpokenHash> {
        (!self.edits.is_empty()).then(|| SpokenHash::of(&self.text))
    }
}

/// Lengths only: book text never reaches a log.
impl fmt::Debug for SpokenForm<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpokenForm")
            .field("sentence_id", &self.sentence.id)
            .field("edits", &self.edits.len())
            .field("text_chars", &self.text.chars().count())
            .finish()
    }
}

fn edited(text: &str, edits: &[Edit]) -> String {
    let mut edited = String::with_capacity(text.len() + edits.iter().map(|edit| edit.spoken.len()).sum::<usize>());
    let mut done = 0;
    for edit in edits {
        edited.push_str(&text[done..edit.range.start]);
        edited.push_str(&edit.spoken);
        done = edit.range.end;
    }
    edited.push_str(&text[done..]);
    edited
}

/// Stands for the exact words of one sentence, so that a clip says what its name says. It only has to tell apart the few ways one sentence
/// can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpokenHash(u64);

impl SpokenHash {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    const HEX_DIGITS: usize = 16;

    /// FNV-1a 64 of the text as it is: `text_hash` takes `US` for `us`, but the voice may not.
    fn of(text: &str) -> Self {
        Self(text.bytes().fold(Self::FNV_OFFSET, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(Self::FNV_PRIME)))
    }

    /// Reads what `Display` writes.
    pub fn parse(hex: &str) -> Option<Self> {
        let is_hash = hex.len() == Self::HEX_DIGITS && hex.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        is_hash.then(|| u64::from_str_radix(hex, 16).ok()).flatten().map(Self)
    }
}

impl fmt::Display for SpokenHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

#[cfg(test)]
mod tests;
