//! `ListVoices`, `SpeakSentence`, `SpeakVoiceSample`, the read-ahead controls, prepare jobs, the speech worker, the
//! read-ahead and the helper fill (a paired computer making the audio).

mod clip_finisher;
mod control;
#[cfg(test)]
pub(crate) mod fakes;
mod helper_fill;
#[cfg(test)]
mod helper_sim;
mod left_out;
mod list_voices;
mod prepare;
mod read_ahead;
mod read_ahead_plan;
mod speak_sentence;
mod voice_sample;
mod words;
mod worker;

pub use control::{GetSpeechStats, SetReadAheadMinutes, SpeechStats, StopAllReadAhead, StopReadAhead};
pub use helper_fill::{
    GREEN_RTF_TIMES_RATE, HELPER_AHEAD_MINUTES, HELPER_ASK_AGAIN_AFTER, HELPER_COLD_GRACE, HELPER_CONNECT_WAIT, HELPER_MAX_IN_FLIGHT_ITEMS,
    HELPER_MAX_IN_FLIGHT_MS, HELPER_NOW_GRACE, HelperFill, HelperFillDeps, HelperFillStats, HelperFillStatus, HelperPrepareProgress, HelperWait, UrgentWait,
    lost_read_ahead_minutes,
};
pub(crate) use left_out::LeftOut;
pub use list_voices::{ListVoices, VoiceList};
pub use prepare::{PrepareArgs, PrepareDeps, PrepareJobs, PrepareStatus};
pub use read_ahead::{ListenerPosition, ReadAhead, ReadAheadDeps, ReadAheadOutcome, ReadAheadSettings};
pub use read_ahead_plan::{ReadAheadInput, ReadAheadPlan, plan_read_ahead, playback_order};
pub use speak_sentence::{SpeakSentence, SpeakSentenceArgs, SpeakSentenceDeps, SpokenSentence};
pub use voice_sample::{SpeakVoiceSample, VOICE_SAMPLE_TEXT, VOICE_SAMPLE_VERSION, VoiceSampleArgs};
pub use words::SpokenWords;
pub(crate) use worker::elapsed_ms;
pub use worker::{CancelHandle, SpeechJob, SpeechOutcome, SpeechPriority, SpeechTicket, SpeechWorker, SynthesisGate, SynthesisTimings};
