use std::sync::Arc;

use lectrice_domain::{AppResult, Audio, AudioDecoder, AudioEncoder, PauseStyle};

/// The last step before a clip is given out. The cache holds neutral clips; the listener's pauses are made here, so a changed setting costs
/// no new speech and one rule holds for every player.
pub(crate) struct ClipFinisher {
    decoder: Arc<dyn AudioDecoder>,
    encoder: Arc<dyn AudioEncoder>,
}

impl ClipFinisher {
    pub fn new(decoder: Arc<dyn AudioDecoder>, encoder: Arc<dyn AudioEncoder>) -> Self {
        Self { decoder, encoder }
    }

    /// The clips, each with the ms of the pause after it, as one.
    pub fn finish(&self, clips: &[(&[u8], u32)], style: PauseStyle) -> AppResult<Vec<u8>> {
        let mut heard = Audio::default();
        for (clip, pause_ms) in clips {
            let Audio { samples, sample_rate } = style.finish(self.decoder.decode(clip)?, *pause_ms);
            heard.sample_rate = sample_rate;
            heard.samples.extend(samples);
        }
        self.encoder.encode(&heard)
    }
}
