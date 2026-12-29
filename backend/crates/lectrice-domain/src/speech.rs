use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::{DocumentId, SentenceId, VoiceId};
use crate::spoken::{SpokenForm, SpokenHash};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    pub id: VoiceId,
    pub name: String,
    pub language: VoiceLanguage,
    pub gender: VoiceGender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VoiceLanguage {
    #[serde(rename = "en-US")]
    EnUs,
    #[serde(rename = "en-GB")]
    EnGb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceGender {
    Female,
    Male,
}

/// Speech is always made at 1x; the player applies the listener's speed.
#[derive(Clone, PartialEq, Eq)]
pub struct SpeechRequest {
    pub text: String,
    pub voice_id: VoiceId,
}

/// Mono PCM samples in -1.0..=1.0.
#[derive(Clone, PartialEq, Default)]
pub struct Audio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

// Neither the text nor the samples reach a log: `Debug` shows lengths only.

impl fmt::Debug for SpeechRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpeechRequest").field("text_chars", &self.text.chars().count()).field("voice_id", &self.voice_id).finish()
    }
}

impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio").field("samples", &self.samples.len()).field("sample_rate", &self.sample_rate).finish()
    }
}

/// One cached sentence clip. The cleaner version is part of the key because re-cleaning renumbers sentences.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioKey {
    pub document_id: DocumentId,
    pub cleaner_version: u32,
    pub engine_id: String,
    pub voice_id: VoiceId,
    pub sentence_id: SentenceId,
    /// The words that are spoken, when corrections changed them. `None` for all other sentences, so their clips are named as they always were.
    pub correction: Option<SpokenHash>,
}

impl AudioKey {
    /// The clip of `form`, from the same book and in the same voice as this one.
    pub fn saying(&self, form: &SpokenForm<'_>) -> Self {
        Self { sentence_id: form.sentence_id(), correction: form.correction(), ..self.clone() }
    }
}

/// One stored voice sample. Raising `version` (when the sample text changes) makes older samples unused.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VoiceSampleKey {
    pub engine_id: String,
    pub voice_id: VoiceId,
    pub text: SampleText,
    pub version: u32,
}

/// Which of the app's own texts a sample says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleText {
    /// The sentence that lets a voice be heard.
    Voice,
    /// A sentence of the text that lets the pauses be heard.
    Pauses(SentenceId),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn voice_serializes_like_spec_section_7() {
        let voice = Voice { id: VoiceId::new("af_heart"), name: "Heart".into(), language: VoiceLanguage::EnUs, gender: VoiceGender::Female };
        let expected = json!({ "id": "af_heart", "name": "Heart", "language": "en-US", "gender": "female" });
        assert_eq!(serde_json::to_value(voice).unwrap(), expected);
    }
}
