use std::path::Path;
use std::sync::Arc;

use lectrice_domain::quiet::neutral;
use lectrice_domain::{AppError, AppResult, Audio, ErrorName, SpeechEngine, SpeechRequest, Voice};
use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};

use super::deferred::{DeferredEngineInfo, DeferredSpeechEngine};
use super::kokoro_facts::{self, KokoroSettings, KokoroVariant};
use super::voices;

const FP32_MODEL_FILE: &str = "model.onnx";
/// The model file name in sherpa-onnx's int8 Kokoro bundle.
const INT8_MODEL_FILE: &str = "model.int8.onnx";
const VOICES_FILE: &str = "voices.bin";
const TOKENS_FILE: &str = "tokens.txt";
/// British voices use the US lexicon too in v1 (spec §10); the lexicon is fixed per engine.
const LEXICON_FILE: &str = "lexicon-us-en.txt";
const ESPEAK_DATA_DIR: &str = "espeak-ng-data";
const ESPEAK_REQUIRED_FILES: [&str; 4] = ["phontab", "phonindex", "phondata", "intonations"];
const NUL: char = '\0';
/// sherpa-onnx cuts no quiet part: that is for [`neutral`], and the pauses of the listener's setting are added later. It has to stand in
/// each request, because there sherpa-onnx's own default (0.2) means "what the engine was made with", which is 0.2, too.
const SILENCE_AS_MADE: f32 = 1.0;

type NoProgress = fn(&[f32], f32) -> bool;

const fn model_file(variant: KokoroVariant) -> &'static str {
    match variant {
        KokoroVariant::Fp32 => FP32_MODEL_FILE,
        KokoroVariant::Int8 => INT8_MODEL_FILE,
    }
}

/// Kokoro 82M through sherpa-onnx. Exposes only the English voices and always speaks at 1x.
pub struct KokoroSpeechEngine {
    tts: OfflineTts,
    sample_rate: u32,
    variant: KokoroVariant,
}

impl KokoroSpeechEngine {
    pub const REVISION: &'static str = kokoro_facts::REVISION;
    pub const SAMPLE_RATE: u32 = kokoro_facts::SAMPLE_RATE;
    pub const VOICE_COUNT: usize = kokoro_facts::VOICE_COUNT;

    /// Fails with `SpeechEngineUnavailable` instead of creating sherpa-onnx with a bad config, which would exit the process.
    pub fn load(settings: &KokoroSettings) -> AppResult<Self> {
        let config = engine_config(settings)?;
        let Some(tts) = OfflineTts::create(&config) else {
            return Err(unavailable("sherpa-onnx could not create the Kokoro engine"));
        };
        let speakers = usize::try_from(tts.num_speakers()).unwrap_or_default();
        if speakers < Self::VOICE_COUNT {
            return Err(unavailable(format!("the model has {speakers} voices, expected at least {}", Self::VOICE_COUNT)));
        }
        let sample_rate = u32::try_from(tts.sample_rate()).map_err(|_| unavailable("the model reports an invalid sample rate"))?;
        Ok(Self { tts, sample_rate, variant: settings.variant })
    }

    /// The voices any Kokoro bundle offers, without loading one (a shell can list them before the model is ready).
    pub fn voice_catalog() -> Vec<Voice> {
        kokoro_facts::voices()
    }

    /// An engine that answers id, revision, voices and sample rate at once and loads the model only when it first
    /// speaks (or on [`DeferredSpeechEngine::preload`]). `engine_id` is the bundle's own id when the shell has one.
    pub fn deferred(settings: KokoroSettings, engine_id: Option<String>) -> DeferredSpeechEngine {
        let info = DeferredEngineInfo {
            engine_id: engine_id.unwrap_or_else(|| settings.variant.engine_id().to_string()),
            revision: Self::REVISION.to_string(),
            sample_rate: Self::SAMPLE_RATE,
            voices: kokoro_facts::voices(),
        };
        let declared_id = info.engine_id.clone();
        DeferredSpeechEngine::new(info, move || {
            let engine = Self::load(&settings)?;
            Ok(Arc::new(RenamedEngine { inner: engine, engine_id: declared_id.clone() }) as Arc<dyn SpeechEngine>)
        })
    }
}

/// The Kokoro engine under the bundle id the deferred engine promised.
struct RenamedEngine {
    inner: KokoroSpeechEngine,
    engine_id: String,
}

impl SpeechEngine for RenamedEngine {
    fn id(&self) -> &str {
        &self.engine_id
    }

    fn voices(&self) -> Vec<Voice> {
        self.inner.voices()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn synthesize(&self, request: SpeechRequest) -> AppResult<Audio> {
        self.inner.synthesize(request)
    }

    fn revision(&self) -> &str {
        self.inner.revision()
    }

    fn is_loaded(&self) -> bool {
        self.inner.is_loaded()
    }
}

impl SpeechEngine for KokoroSpeechEngine {
    fn id(&self) -> &str {
        self.variant.engine_id()
    }

    fn voices(&self) -> Vec<Voice> {
        voices::all()
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn synthesize(&self, request: SpeechRequest) -> AppResult<Audio> {
        let Some(sid) = voices::speaker_id(&request.voice_id) else {
            return Err(AppError::new(ErrorName::VoiceUnknown).with_detail(format!("voice {}", request.voice_id)));
        };
        // sherpa-onnx panics on NUL bytes in the text.
        let text = request.text.replace(NUL, "");
        if text.trim().is_empty() {
            return Ok(Audio { samples: Vec::new(), sample_rate: self.sample_rate });
        }

        let generation = GenerationConfig { sid, silence_scale: SILENCE_AS_MADE, ..GenerationConfig::default() };
        let Some(generated) = self.tts.generate_with_config(&text, &generation, None::<NoProgress>) else {
            return Err(AppError::new(ErrorName::SpeechSynthesisFailed).with_detail(format!("sherpa-onnx returned no audio for voice {}", request.voice_id)));
        };
        Ok(neutral(Audio { samples: generated.samples().to_vec(), sample_rate: self.sample_rate }))
    }

    fn revision(&self) -> &str {
        Self::REVISION
    }
}

fn engine_config(settings: &KokoroSettings) -> AppResult<OfflineTtsConfig> {
    let dir = &settings.model_dir;
    if !dir.is_dir() {
        return Err(unavailable(format!("model directory not found: {}", dir.display())));
    }
    let espeak_dir = dir.join(ESPEAK_DATA_DIR);
    for file in ESPEAK_REQUIRED_FILES {
        existing_file(&espeak_dir.join(file))?;
    }
    let num_threads = i32::try_from(settings.num_threads).ok().filter(|threads| *threads > 0).ok_or_else(|| unavailable("num_threads must be at least 1"))?;
    let provider = settings.provider.trim();
    if provider.is_empty() || provider.contains(NUL) {
        return Err(unavailable("provider must be a non-empty name"));
    }

    let kokoro = OfflineTtsKokoroModelConfig {
        model: Some(existing_file(&dir.join(model_file(settings.variant)))?),
        voices: Some(existing_file(&dir.join(VOICES_FILE))?),
        tokens: Some(existing_file(&dir.join(TOKENS_FILE))?),
        lexicon: Some(existing_file(&dir.join(LEXICON_FILE))?),
        data_dir: Some(utf8(&espeak_dir)?),
        ..OfflineTtsKokoroModelConfig::default()
    };
    let model = OfflineTtsModelConfig { kokoro, num_threads, provider: Some(provider.to_string()), ..OfflineTtsModelConfig::default() };
    Ok(OfflineTtsConfig { model, ..OfflineTtsConfig::default() })
}

fn existing_file(path: &Path) -> AppResult<String> {
    if !path.is_file() {
        return Err(unavailable(format!("missing model file {}", path.display())));
    }
    utf8(path)
}

fn utf8(path: &Path) -> AppResult<String> {
    path.to_str().map(str::to_owned).ok_or_else(|| unavailable(format!("model path is not UTF-8: {}", path.display())))
}

fn unavailable(detail: impl Into<String>) -> AppError {
    AppError::new(ErrorName::SpeechEngineUnavailable).with_detail(detail)
}
