use std::sync::Arc;
use std::time::Instant;

use lectrice_domain::{
    AppError, AppResult, AudioDecoder, AudioEncoder, AudioKey, Block, BlockKind, Document, DocumentId, ErrorName, PauseStyle, ReadAloud, SampleText, Sentence,
    SentenceId, SpeechEngine, SpeechRequest, VoiceId, VoiceSampleCache, VoiceSampleKey, pauses_in,
};
use tracing::{info, warn};

use super::clip_finisher::ClipFinisher;
use super::speak_sentence::SpokenSentence;
use super::worker::{SpeechJob, SpeechPriority, SpeechWorker, elapsed_ms};
use crate::{RequestContext, UseCase};

/// The one sample sentence for every voice and model (our own line, so no book text is involved).
pub const VOICE_SAMPLE_TEXT: &str = "This is how I sound when I read your books aloud.";
/// Raise it whenever [`VOICE_SAMPLE_TEXT`] changes, so samples of the old text aren't played.
pub const VOICE_SAMPLE_VERSION: u32 = 1;
/// A page of our own to hear the pauses on: after a title, at a comma, between two sentences and between two paragraphs.
const PAUSES_SAMPLE: [(BlockKind, &[&str]); 3] = [
    (BlockKind::Heading, &["The Harbour in Winter"]),
    (BlockKind::Paragraph, &["When the last boat had gone, only the lamps were awake.", "A dog ran along the pier and back again."]),
    (BlockKind::Paragraph, &["In the morning there was snow on every deck."]),
];
/// Raise it whenever [`PAUSES_SAMPLE`] changes.
const PAUSES_SAMPLE_VERSION: u32 = 1;
/// Samples go through the speech worker like sentences, so they need a sentence key. No PDF hashes to these ids.
const SAMPLE_DOCUMENT_ID: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const PAUSES_DOCUMENT_ID: &str = "0000000000000000000000000000000000000000000000000000000000000001";

#[derive(Debug, Clone)]
pub struct VoiceSampleArgs {
    pub voice_id: VoiceId,
    /// Some sentences with these pauses, for the setting; `None` is the one sentence that lets the voice be heard.
    pub pauses: Option<PauseStyle>,
}

/// A voice's sample: from disk when it was made before, else made now (at the highest priority) and kept on disk.
pub struct SpeakVoiceSample {
    engine: Arc<dyn SpeechEngine>,
    worker: Arc<SpeechWorker>,
    samples: Arc<dyn VoiceSampleCache>,
    encoder: Arc<dyn AudioEncoder>,
    finisher: ClipFinisher,
}

impl SpeakVoiceSample {
    pub fn new(
        engine: Arc<dyn SpeechEngine>,
        worker: Arc<SpeechWorker>,
        samples: Arc<dyn VoiceSampleCache>,
        encoder: Arc<dyn AudioEncoder>,
        decoder: Arc<dyn AudioDecoder>,
    ) -> Self {
        Self { engine, worker, samples, finisher: ClipFinisher::new(decoder, encoder.clone()), encoder }
    }

    /// Kept without pauses, as all clips are.
    fn clip(&self, ctx: &RequestContext, voice_id: &VoiceId, sample: SampleText, text: &str) -> AppResult<Vec<u8>> {
        let (document_id, sentence_id, version) = match sample {
            SampleText::Voice => (SAMPLE_DOCUMENT_ID, SentenceId(0), VOICE_SAMPLE_VERSION),
            SampleText::Pauses(sentence) => (PAUSES_DOCUMENT_ID, sentence, PAUSES_SAMPLE_VERSION),
        };
        let engine_id = self.engine.id().to_string();
        let key = VoiceSampleKey { engine_id: engine_id.clone(), voice_id: voice_id.clone(), text: sample, version };
        match self.samples.get(&key) {
            Ok(Some(bytes)) => {
                info!(service = Self::NAME, voice_id = %voice_id, ?sample, bytes = bytes.len(), "voice sample found");
                return Ok(bytes);
            }
            Ok(None) => {}
            Err(error) => warn!(service = Self::NAME, voice_id = %voice_id, ?sample, error = %error, "voice sample unreadable, making it again"),
        }

        let started = Instant::now();
        let document_id = DocumentId::parse(document_id)?;
        let job = SpeechJob {
            key: AudioKey { document_id, cleaner_version: version, engine_id, voice_id: voice_id.clone(), sentence_id, correction: None },
            request: SpeechRequest { text: text.to_string(), voice_id: voice_id.clone() },
            priority: SpeechPriority::Now,
        };
        let audio = self.worker.submit(job).wait_unless_cancelled(&ctx.cancellation)?;
        let bytes = self.encoder.encode(&audio)?;
        info!(service = Self::NAME, voice_id = %voice_id, ?sample, bytes = bytes.len(), wait_ms = elapsed_ms(started), "voice sample made");
        // The sample still plays from memory when it can't be kept.
        match self.samples.put(&key, &bytes) {
            Ok(()) => info!(service = Self::NAME, voice_id = %voice_id, ?sample, bytes = bytes.len(), "voice sample saved"),
            Err(error) => warn!(service = Self::NAME, voice_id = %voice_id, ?sample, error = %error, "voice sample could not be saved"),
        }
        Ok(bytes)
    }

    /// By the same rule as a book.
    fn with_pauses(&self, ctx: &RequestContext, voice_id: &VoiceId, style: PauseStyle) -> AppResult<Vec<u8>> {
        let page = pauses_sample()?;
        let read: Vec<(usize, &Sentence)> = page.read_in_order(ReadAloud::default()).collect();
        let clips =
            read.iter().map(|(_, sentence)| self.clip(ctx, voice_id, SampleText::Pauses(sentence.id), &sentence.text)).collect::<AppResult<Vec<Vec<u8>>>>()?;
        let pauses = pauses_in(&page.blocks, &read).into_iter().map(|pause| pause.map_or(0, |kind| style.added_ms(kind)));
        self.finisher.finish(&clips.iter().map(Vec::as_slice).zip(pauses).collect::<Vec<_>>(), style)
    }
}

impl UseCase for SpeakVoiceSample {
    const NAME: &'static str = "SpeakVoiceSample";
    type Args = VoiceSampleArgs;
    type Output = SpokenSentence;

    fn run(&self, ctx: &RequestContext, args: VoiceSampleArgs) -> AppResult<SpokenSentence> {
        let VoiceSampleArgs { voice_id, pauses } = args;
        info!(service = Self::NAME, request_id = %ctx.request_id, voice_id = %voice_id, ?pauses, "speaking voice sample");
        if !self.engine.voices().iter().any(|voice| voice.id == voice_id) {
            return Err(AppError::new(ErrorName::VoiceUnknown).with_detail(format!("voice {voice_id}")));
        }
        let bytes = match pauses {
            Some(style) => self.with_pauses(ctx, &voice_id, style)?,
            None => self.clip(ctx, &voice_id, SampleText::Voice, VOICE_SAMPLE_TEXT)?,
        };
        Ok(SpokenSentence { bytes, mime_type: self.encoder.mime_type().to_string(), ready_ahead_ms: 0, pause_ms: 0 })
    }
}

fn pauses_sample() -> AppResult<Document> {
    let mut ids = (0..).map(SentenceId);
    let blocks = (0..).zip(PAUSES_SAMPLE).map(|(id, (kind, texts))| Block {
        id,
        kind,
        level: None,
        page_index: 1,
        spoken: true,
        text: None,
        sentences: texts.iter().zip(&mut ids).map(|(text, id)| Sentence { id, text: text.to_string(), page_index: 1, speech_text: None }).collect(),
        cue: None,
        image: None,
    });
    Ok(Document {
        blocks: blocks.collect(),
        id: DocumentId::parse(PAUSES_DOCUMENT_ID)?,
        title: String::new(),
        source_file_name: String::new(),
        page_count: 1,
        cleaner_version: PAUSES_SAMPLE_VERSION,
        pages: Vec::new(),
        toc: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::exports::fakes::CountingDecoder;
    use crate::speech::fakes::{CountingEncoder, GatedEngine, SAMPLE_RATE};

    #[derive(Default)]
    struct MemorySamples {
        stored: Mutex<HashMap<VoiceSampleKey, Vec<u8>>>,
        failing: bool,
    }

    impl VoiceSampleCache for MemorySamples {
        fn get(&self, key: &VoiceSampleKey) -> AppResult<Option<Vec<u8>>> {
            Ok(self.stored.lock().unwrap().get(key).cloned())
        }

        fn put(&self, key: &VoiceSampleKey, bytes: &[u8]) -> AppResult<()> {
            if self.failing {
                return Err(AppError::new(ErrorName::StorageFull));
            }
            self.stored.lock().unwrap().insert(key.clone(), bytes.to_vec());
            Ok(())
        }
    }

    fn service(samples: Arc<MemorySamples>) -> (Arc<GatedEngine>, SpeakVoiceSample) {
        let engine = Arc::new(GatedEngine::open());
        let worker = Arc::new(SpeechWorker::start(engine.clone()).unwrap());
        (engine.clone(), SpeakVoiceSample::new(engine, worker, samples, Arc::new(CountingEncoder), Arc::new(CountingDecoder)))
    }

    fn sample(service: &SpeakVoiceSample, voice: &str) -> AppResult<SpokenSentence> {
        service.run(&RequestContext::new("test"), VoiceSampleArgs { voice_id: VoiceId::new(voice), pauses: None })
    }

    #[test]
    fn the_first_sample_is_made_and_kept_and_the_next_one_is_read_back() {
        let samples = Arc::new(MemorySamples::default());
        let (engine, service) = service(samples.clone());

        let first = sample(&service, "af_heart").unwrap();
        let second = sample(&service, "af_heart").unwrap();

        assert_eq!(first, second);
        assert_eq!(String::from_utf8(first.bytes).unwrap(), format!("{SAMPLE_RATE}:{}", VOICE_SAMPLE_TEXT.len() * 100));
        assert_eq!(engine.spoken(), [VOICE_SAMPLE_TEXT]);
        let stored = samples.stored.lock().unwrap();
        let key = stored.keys().next().unwrap();
        assert_eq!((key.engine_id.as_str(), key.voice_id.as_str(), key.version), ("fake-engine", "af_heart", VOICE_SAMPLE_VERSION));
    }

    /// Each setting has the same speech, so going through them costs the voice only once.
    #[test]
    fn the_sample_of_the_pauses_is_as_long_as_the_setting_says() {
        let (engine, service) = service(Arc::default());
        let ms = |style| {
            let spoken = service.run(&RequestContext::new("test"), VoiceSampleArgs { voice_id: VoiceId::new("af_heart"), pauses: Some(style) }).unwrap();
            let samples: u64 = String::from_utf8(spoken.bytes).unwrap().split_once(':').unwrap().1.parse().unwrap();
            samples * 1_000 / u64::from(SAMPLE_RATE)
        };

        let (short, natural, long) = (ms(PauseStyle::Short), ms(PauseStyle::Natural), ms(PauseStyle::Long));

        assert_eq!((natural - short, long - short), (700 + 250 + 550, 950 + 500 + 900), "after the title, a sentence and a paragraph");
        assert_eq!(engine.spoken().len(), 4);
    }

    #[test]
    fn a_sample_that_cannot_be_saved_still_plays() {
        let (_, service) = service(Arc::new(MemorySamples { failing: true, ..MemorySamples::default() }));

        assert!(!sample(&service, "bm_lewis").unwrap().bytes.is_empty());
    }

    #[test]
    fn an_unknown_voice_is_refused() {
        let (engine, service) = service(Arc::default());

        assert_eq!(sample(&service, "zz_nobody").unwrap_err().primary(), ErrorName::VoiceUnknown);
        assert!(engine.spoken().is_empty());
    }
}
