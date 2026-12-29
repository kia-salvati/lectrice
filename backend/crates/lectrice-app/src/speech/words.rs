//! The one way from a sentence of a book to the voice: player, read-ahead, prepared chapters, exports and the helper computer all take it, so
//! a sentence is said alike everywhere, and a clip is found under the words it says.

use std::fmt;

use lectrice_domain::{AudioKey, Corrections, Sentence, SpeechRequest, spoken_form};

use super::worker::{SpeechJob, SpeechPriority};

/// What the voice says for one sentence, and the name of the clip it makes.
#[derive(Clone, PartialEq, Eq)]
pub struct SpokenWords {
    pub key: AudioKey,
    pub text: String,
}

impl SpokenWords {
    /// `scope`: the key of any sentence of the same book in the same voice.
    pub(crate) fn of(sentence: &Sentence, scope: &AudioKey, corrections: &Corrections) -> Self {
        let form = spoken_form(sentence, corrections);
        Self { key: scope.saying(&form), text: form.text().to_string() }
    }

    pub(crate) fn job(&self, priority: SpeechPriority) -> SpeechJob {
        SpeechJob { key: self.key.clone(), request: SpeechRequest { text: self.text.clone(), voice_id: self.key.voice_id.clone() }, priority }
    }
}

/// Without the words: book text never reaches a log.
impl fmt::Debug for SpokenWords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpokenWords").field("key", &self.key).field("text_chars", &self.text.chars().count()).finish()
    }
}
