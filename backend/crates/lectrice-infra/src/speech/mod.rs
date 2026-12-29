//! The voice adapter (`KokoroSpeechEngine`, sherpa-onnx; feature `kokoro`), what is known of the voice without it (`kokoro_facts`), and the
//! WAV encoder and decoder (hound).

mod deferred;
#[cfg(feature = "kokoro")]
mod kokoro;
pub mod kokoro_facts;
mod voices;
mod wav;

pub use deferred::{DeferredEngineInfo, DeferredSpeechEngine};
#[cfg(feature = "kokoro")]
pub use kokoro::KokoroSpeechEngine;
pub use kokoro_facts::{KokoroSettings, KokoroVariant};
pub use wav::{WavDecoder, WavEncoder};
#[cfg(feature = "ffmpeg-export")]
pub(crate) use wav::{pcm16_mono, to_pcm16};
