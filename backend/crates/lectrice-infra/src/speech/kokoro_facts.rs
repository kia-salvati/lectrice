//! What is known of Kokoro without the speech library, for an app whose voice speaks in another program: its voices, its sound's rate and
//! revision, and which files and engine ids its bundles have. `KokoroSpeechEngine` is made from the same facts.

use std::path::PathBuf;

use lectrice_domain::Voice;

use super::voices;

/// The front end behind the sound: the pinned sherpa-onnx version with its espeak-ng data and lexicons, plus our own text handling. Raise
/// the last number when the adapter changes what the model hears. Uncut commas (v0.6) are no such change: clips of both kinds fit each
/// other, and with another number a phone and a computer that aren't updated together would refuse each other's clips.
pub const REVISION: &str = "sherpa-onnx-1.13.8/kokoro-1";
/// Kokoro v1.0 always speaks at 24 kHz; a loaded model that says otherwise is refused.
pub const SAMPLE_RATE: u32 = 24_000;
/// How many voices every bundle offers.
pub const VOICE_COUNT: usize = voices::count();

const FP32_ENGINE_ID: &str = "kokoro-v1.0";
const INT8_ENGINE_ID: &str = "kokoro-v1.0-int8";

/// The voices any Kokoro bundle offers: a shell can list them before a model is ready.
pub fn voices() -> Vec<Voice> {
    voices::all()
}

/// Which model bundle `model_dir` holds. Each has its own engine id, so their cached clips never mix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KokoroVariant {
    #[default]
    Fp32,
    Int8,
}

impl KokoroVariant {
    /// Fp32 keeps v0.1's id, so the desktop's cached clips stay valid.
    pub const fn engine_id(self) -> &'static str {
        match self {
            Self::Fp32 => FP32_ENGINE_ID,
            Self::Int8 => INT8_ENGINE_ID,
        }
    }
}

#[derive(Debug, Clone)]
pub struct KokoroSettings {
    pub model_dir: PathBuf,
    pub variant: KokoroVariant,
    pub num_threads: u32,
    /// The onnxruntime execution provider: "cpu", or e.g. "xnnpack" / "nnapi" on Android. sherpa-onnx falls back to
    /// the CPU (and logs it) when the provider isn't in its onnxruntime build.
    pub provider: String,
}
