//! What keeps a phone that floods from filling the computer's time and its log.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::limits::{MESSAGES_AT_ONCE, MESSAGES_PER_SECOND, PHONE_LOG_LINES_PER_MINUTE};
use crate::sync::lock;

const PER_MESSAGE: Duration = Duration::from_nanos(1_000_000_000 / MESSAGES_PER_SECOND as u64);
const LOG_WINDOW: Duration = Duration::from_secs(60);

/// How fast the messages of one phone are read.
pub(super) struct Pace {
    /// When the messages so far would be over at the allowed pace.
    over_at: Instant,
}

impl Pace {
    pub fn new(now: Instant) -> Self {
        Self { over_at: now }
    }

    /// Counts a message; so long to wait before the next one is read.
    pub fn count(&mut self, now: Instant) -> Duration {
        self.over_at = self.over_at.max(now) + PER_MESSAGE;
        self.over_at.saturating_duration_since(now + PER_MESSAGE * MESSAGES_AT_ONCE)
    }

    pub fn is_over(&self, now: Instant) -> bool {
        self.over_at <= now
    }
}

/// The log lines that phones can cause as often as they like go through here, for all phones together.
#[derive(Default)]
pub(super) struct PhoneLog(Mutex<Window>);

#[derive(Default)]
struct Window {
    since: Option<Instant>,
    written: u32,
    left_out: u64,
}

impl PhoneLog {
    /// How many lines were left out before this one; `None` when it is to be left out, too.
    pub fn next(&self, now: Instant) -> Option<u64> {
        let mut window = lock(&self.0);
        if window.since.is_none_or(|since| now.duration_since(since) >= LOG_WINDOW) {
            (window.since, window.written) = (Some(now), 0);
        }
        if window.written >= PHONE_LOG_LINES_PER_MINUTE {
            window.left_out += 1;
            return None;
        }
        window.written += 1;
        Some(std::mem::take(&mut window.left_out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_is_read_at_the_allowed_pace_and_a_phone_that_only_listens_never_waits() {
        let start = Instant::now();
        let (mut pace, mut now, mut read) = (Pace::new(start), start, 0);
        while now < start + Duration::from_secs(20) {
            now += pace.count(now);
            read += 1;
        }
        assert_eq!(read, MESSAGES_AT_ONCE + 20 * MESSAGES_PER_SECOND);

        // Fifty clips a second, more than any computer makes, each answered with the wish for the next one.
        let mut pace = Pace::new(start);
        assert!((0..100_000).all(|clip| pace.count(start + Duration::from_millis(20) * clip).is_zero()));
    }

    #[test]
    fn a_minute_has_only_so_many_lines_and_the_next_one_says_how_many_are_missing() {
        let (log, now) = (PhoneLog::default(), Instant::now());
        assert!((0..PHONE_LOG_LINES_PER_MINUTE).all(|_| log.next(now) == Some(0)));
        assert!((0..500).all(|_| log.next(now + Duration::from_secs(59)).is_none()));
        assert_eq!((log.next(now + LOG_WINDOW), log.next(now + LOG_WINDOW)), (Some(500), Some(0)));
    }
}
