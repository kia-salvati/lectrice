//! Every bound and timing of protocol v1. Both sides enforce the bounds on what they read.

use std::time::Duration;

/// A different major refuses the connection; minors only add optional fields. From minor 1 a phone bounds a clip by the
/// spoken length of its text ([`spoken_length`]); a phone of minor 0 bounds it by the text's characters.
pub const PROTOCOL_MAJOR: u16 = 1;
pub const PROTOCOL_MINOR: u16 = 1;
pub const SPOKEN_LENGTH_MINOR: u16 = 1;

/// The only plaintext on the wire before the handshakes; both handshakes hash it, so it can't be downgraded.
pub const PAIR_PROLOGUE: &[u8] = b"lectrice-link/1 pair\n";
pub const SESSION_PROLOGUE: &[u8] = b"lectrice-link/1 session\n";
pub const MAX_PROLOGUE_BYTES: usize = 32;

/// The service type the computer advertises with mDNS / DNS-SD.
pub const SERVICE_TYPE: &str = "_lectrice._tcp";
pub const DEFAULT_PORT: u16 = 47878;

/// A Noise message (and so a frame) can't be longer.
pub const MAX_FRAME_BYTES: usize = 65_535;
/// A message after its fragments are joined.
pub const MAX_MESSAGE_BYTES: usize = 2 * 1024 * 1024;
/// FLAC bytes per `Clip` chunk.
pub const CLIP_CHUNK_BYTES: usize = 60_000;

pub const MAX_ITEMS_PER_BATCH: usize = 32;
pub const MAX_TEXT_BYTES: usize = 4 * 1024;
/// The longest text a computer speaks for a phone, as [`spoken_length`]; the phone speaks a longer one itself. The slowest voice says so much
/// within [`MAX_CLIP_SECONDS`], also with many numbers and abbreviations: of a longer text the clip may be too long to send, and the voice would
/// have worked for nothing. (Only a text of nothing but initials is said more slowly.)
pub const MAX_SPOKEN_LENGTH: usize = 1_500;
/// So long the voice works for such a text on a busy laptop (20 to 38 seconds were measured, and 50 beside a build and a whole test suite).
/// Nothing can go before a sentence that has begun, so it is also the longest wait of everybody else at the computer.
pub const LONGEST_SENTENCE_WORK: Duration = Duration::from_secs(45);
/// Device names, app versions, engine ids, revisions, voice ids, error names.
pub const MAX_SHORT_TEXT_BYTES: usize = 128;
/// Device and computer names, in characters.
pub const MAX_NAME_CHARS: usize = 40;
pub const MAX_VOICES: usize = 256;
pub const MAX_ENGINES: usize = 16;

/// A clip is never longer than this, and never longer than `max(MIN_CLIP_BOUND_SECONDS, spoken length ÷ CHARS_PER_SECOND_BOUND)`.
pub const MAX_CLIP_SECONDS: u32 = 120;
pub const MIN_CLIP_BOUND_SECONDS: u32 = 10;
pub const CHARS_PER_SECOND_BOUND: u32 = 6;
/// A digit or a sign of a number is read as a word (`192.168.0.1`, `2¹⁴ = 16,384`): it counts as this many characters.
pub const NUMBER_CHAR_WEIGHT: usize = 6;
/// Sample rates a speech engine can have. Every clip bound is `seconds × rate`, so a rate the other side made up
/// (up to 4 GHz fits the field) would lift them all.
pub const MIN_SAMPLE_RATE: u32 = 8_000;
pub const MAX_SAMPLE_RATE: u32 = 48_000;

pub const PAIR_CODE_DIGITS: usize = 6;
pub const PAIR_CODE_LIFETIME: Duration = Duration::from_secs(120);
/// Wrong codes per pairing window, counted across every address; then the window closes and only the computer's user
/// can open a new one (a new code per failure would not lower an attacker's odds).
pub const PAIR_MAX_FAILURES: u32 = 3;
/// Wrong codes per hour across all windows; beyond that pairing waits `PAIR_COOLDOWN`.
pub const PAIR_FAILURES_PER_HOUR: usize = 10;
pub const PAIR_FAILURE_WINDOW: Duration = Duration::from_secs(3600);
pub const PAIR_COOLDOWN: Duration = Duration::from_secs(600);
/// A pairing attempt that makes no progress for this long is dropped (it learned nothing, so it isn't a wrong code).
pub const PAIR_STEP_TIMEOUT: Duration = Duration::from_secs(2);
/// Pairing attempts at the same time, so a staller can't hold the only slot; one per address, so one machine needs
/// several addresses to hold them all.
pub const MAX_PARALLEL_PAIRINGS: usize = 3;
pub const SPAKE2_ID_PHONE: &[u8] = b"lectrice-phone";
pub const SPAKE2_ID_COMPUTER: &[u8] = b"lectrice-desktop";
pub const PAIR_PSK_INFO: &[u8] = b"lectrice-pair-v1";

pub const MAX_PAIRED_PHONES: usize = 8;
pub const MAX_PAIRED_COMPUTERS: usize = 4;

/// A paired phone's budget, so it can't starve the computer's own read-ahead and exports: after this many urgent items in
/// a row from one phone, its next urgent item waits like a fill item; and a phone that had this many items made within a
/// minute waits while the computer has speech of its own to make. A computer with nothing else to do makes them all:
/// a fast one gets through the budget in seconds, and a phone doesn't ask again for what was refused.
pub const PHONE_URGENT_IN_A_ROW: u32 = 4;
pub const PHONE_ITEMS_PER_MINUTE: usize = 240;
/// While the computer has speech of its own to make, a phone may use one second in so many of its voice, however long the sentences are.
pub const PHONE_SHARE_OF_WORK: u32 = 2;
/// So much a phone may be ahead of its share before its plan waits, and before the sentences its player needs now are refused. The second has
/// room for the longest sentence on top, so that a plan never takes the room of those.
pub const PHONE_WORK_AHEAD: Duration = Duration::from_secs(15);
pub const PHONE_URGENT_WORK_AHEAD: Duration = PHONE_WORK_AHEAD.saturating_add(LONGEST_SENTENCE_WORK);
/// What one phone may have waiting on the computer. The phone's own flow control keeps a
/// dozen items in flight; a phone that ignores it gets `HelperBusy` for the items past this many waiting ones.
pub const MAX_QUEUED_ITEMS_PER_PHONE: usize = 256;
/// Made clips waiting for a slow phone to read them: past this many bytes the computer stops making that phone's
/// items (`HelperBusy`) until it has caught up.
pub const CLIP_BACKLOG_BYTES: usize = 8 * 1024 * 1024;
/// Everything waiting to be written to one phone (clips, pongs, failures): past this the phone isn't reading and
/// the session ends, so a phone that only sends can't grow the computer's memory.
pub const MAX_OUTBOX_BYTES: usize = 16 * 1024 * 1024;

/// A phone's messages are read at this pace, after so many at once. It asks for a sentence when it gets one and says every five seconds that it
/// is there, so only one that floods has to wait; its connection stays.
pub const MESSAGES_PER_SECOND: u32 = 100;
pub const MESSAGES_AT_ONCE: u32 = 1_000;
/// Log lines a minute about what phones do; the next one says how many were left out.
pub const PHONE_LOG_LINES_PER_MINUTE: u32 = 60;

/// The server's guards against floods. Session (IK) failures are counted per source address and never
/// lock out pairing or other phones.
pub const MAX_HALF_OPEN_CONNECTIONS: usize = 16;
/// Handshakes under way from one address, so one machine can't hold every half-open slot.
pub const MAX_HALF_OPEN_PER_ADDRESS: usize = 4;
/// Phones with a session.
pub const MAX_SESSIONS: usize = 8;
/// Sessions of one phone that are ending while it opens the next. They are cut at once and gone in a fraction of a second, and a phone waits
/// at least a second between two connections, so only one that comes back much too fast has more.
pub const MAX_ENDING_SESSIONS: usize = 3;
pub const FAILED_HANDSHAKES_BEFORE_BACKOFF: u32 = 3;
pub const HANDSHAKE_BACKOFF: Duration = Duration::from_secs(60);
/// Addresses the back-off remembers; the oldest entry goes first (a machine can take many addresses).
pub const MAX_BACKOFF_ADDRESSES: usize = 1024;

/// The phone's waits between reconnect attempts: 1, 2, 5, 10, 30 s, then every 60 s.
pub const RECONNECT_DELAYS: [Duration; 6] =
    [Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(5), Duration::from_secs(10), Duration::from_secs(30), Duration::from_secs(60)];

/// How long to wait after `failures` attempts in a row failed (the first retry follows the first failure).
pub fn reconnect_delay(failures: u32) -> Duration {
    let index = usize::try_from(failures.saturating_sub(1)).unwrap_or(usize::MAX).min(RECONNECT_DELAYS.len() - 1);
    RECONNECT_DELAYS[index]
}

/// Timings both sides use; tests shorten them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// TCP connect plus the whole handshake.
    pub handshake: Duration,
    /// A ping goes out after this long without sending anything.
    pub ping_every: Duration,
    /// The link counts as lost after this long without receiving anything (3 missed pongs).
    pub dead_after: Duration,
    /// A write that can't progress for this long ends the session.
    pub write_stall: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            handshake: Duration::from_secs(5),
            ping_every: Duration::from_secs(5),
            dead_after: Duration::from_secs(15),
            write_stall: Duration::from_secs(15),
        }
    }
}

/// The length of a text for its clip bound: its characters, with the digits and signs of numbers counting more.
pub fn spoken_length(text: &str) -> usize {
    let numeric = |character: &char| character.is_numeric() || matches!(character, '=' | '/' | '%' | '+' | '×' | '.' | ':' | '@');
    text.chars().map(|character| if numeric(&character) { NUMBER_CHAR_WEIGHT } else { 1 }).sum()
}

/// The length a phone of `phone_minor` bounds a clip of `text` by. An older phone ends the session at a clip longer than
/// its own bound, so the computer must not send it one.
pub fn clip_text_length(text: &str, phone_minor: u16) -> usize {
    if phone_minor >= SPOKEN_LENGTH_MINOR { spoken_length(text) } else { text.chars().count() }
}

/// The longest clip, in samples, the phone accepts for a text of `text_chars` spoken length ([`spoken_length`]).
pub fn max_clip_samples(text_chars: usize, sample_rate: u32) -> u64 {
    let by_text = u32::try_from(text_chars).unwrap_or(u32::MAX) / CHARS_PER_SECOND_BOUND;
    let seconds = by_text.clamp(MIN_CLIP_BOUND_SECONDS, MAX_CLIP_SECONDS);
    u64::from(seconds) * u64::from(sample_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The longest sentence of the seven test books has 968 characters; even a slow voice (10 characters a second) makes it
    /// in 97 seconds. A cancelled item, whose text is no longer known, gets the bound of any clip.
    #[test]
    fn the_longest_sentence_of_the_books_and_a_cancelled_item_fit_their_bounds() {
        let rate = 24_000;
        assert!(max_clip_samples(968, rate) >= 97 * u64::from(rate));
        assert_eq!(max_clip_samples(usize::MAX, rate), u64::from(MAX_CLIP_SECONDS) * u64::from(rate));
        assert_eq!(max_clip_samples(0, rate), u64::from(MIN_CLIP_BOUND_SECONDS) * u64::from(rate));
    }

    /// Measured with sentences of about this length in the slowest voice: so much of the spoken length it says in a second of sound (with many
    /// abbreviations; 14.6 with numbers, 15 with prose), and so much was made in a second of work on a busy laptop.
    /// `lectrice-infra/tests/longest_sentence.rs` measures it again.
    #[test]
    fn the_longest_sentence_fits_its_clip_in_the_slowest_voice_and_the_time_that_is_kept_for_it() {
        const SAID_IN_A_SECOND: f64 = 13.3;
        const MADE_IN_A_SECOND: f64 = 40.0;
        let longest = MAX_SPOKEN_LENGTH as f64;
        assert!(longest / SAID_IN_A_SECOND < f64::from(MAX_CLIP_SECONDS));
        assert!(longest / MADE_IN_A_SECOND < LONGEST_SENTENCE_WORK.as_secs_f64());
        assert_eq!(max_clip_samples(MAX_SPOKEN_LENGTH, 1), u64::from(MAX_CLIP_SECONDS), "and nothing else makes the clip too long");
    }

    /// A short line of numbers is read slowly: an address of 18 characters takes about 12 seconds.
    #[test]
    fn a_short_sentence_of_numbers_has_room_for_its_words() {
        let rate = 24_000;
        assert!(max_clip_samples(spoken_length("192.168.100.254/30"), rate) >= 16 * u64::from(rate));
        assert_eq!(spoken_length("Lamp"), 4);
    }

    /// Since commas are as long as the voice makes them, clips are longer. The slowest voice, measured with lists that are nearly all commas:
    /// the numbers from 1 to 40, a version number, the alphabet, and 40 words. (A clip that doesn't fit is only made on the phone.)
    #[test]
    fn whole_commas_have_room() {
        let numbers: Vec<String> = (1..=40).map(|number| number.to_string()).collect();
        let letters: Vec<String> = ('A'..='Z').map(String::from).collect();
        let version = numbers[..20].join(".");
        for (text, seconds) in
            [(numbers.join(", "), 29.5), (version, 16.7), (letters.join(", "), 10.2), (["red", "blue", "tan", "grey"].repeat(10).join(", "), 22.4)]
        {
            assert!(max_clip_samples(clip_text_length(&text, PROTOCOL_MINOR), 1_000) as f64 >= seconds * 1_000.0, "{seconds}");
        }
    }

    /// A phone from before the spoken length ends the session at a clip longer than its characters allow.
    #[test]
    fn a_phone_of_minor_0_is_sent_no_clip_longer_than_its_characters_allow() {
        let (rate, address) = (24_000, "192.168.100.254/30");
        assert_eq!(max_clip_samples(clip_text_length(address, 0), rate), u64::from(MIN_CLIP_BOUND_SECONDS) * u64::from(rate));
        assert_eq!(clip_text_length(address, SPOKEN_LENGTH_MINOR), spoken_length(address));
        assert_eq!(clip_text_length(address, PROTOCOL_MINOR), spoken_length(address), "this build's own phone");
    }
}
