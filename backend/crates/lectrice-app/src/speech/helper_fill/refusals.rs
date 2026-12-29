//! What the helper said no to. Most of it, it will never make (a sentence that is too long for it, say): the phone makes that itself. Only
//! `HelperBusy` passes: such a sentence is asked for again later, but not for ever.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use lectrice_domain::{AudioKey, DocumentId, ErrorName};

/// So long after `HelperBusy` the listener's plan asks for the sentence again: the computer's own work or a slow network needs a moment.
pub const HELPER_ASK_AGAIN_AFTER: Duration = Duration::from_secs(10);
/// So many times a sentence is refused with `HelperBusy` before the phone makes it itself.
pub(super) const MAX_BUSY_ANSWERS: u32 = 3;

struct Refusal {
    times: u32,
    /// `None`: never again.
    ask_from: Option<Instant>,
}

pub(super) struct Refusals {
    by_key: HashMap<AudioKey, Refusal>,
    ask_again_after: Duration,
}

impl Refusals {
    pub(super) fn new(ask_again_after: Duration) -> Self {
        Self { by_key: HashMap::new(), ask_again_after }
    }

    /// True when the helper won't be asked for this sentence any more.
    pub(super) fn note(&mut self, key: &AudioKey, error: ErrorName) -> bool {
        let refusal = self.by_key.entry(key.clone()).or_insert(Refusal { times: 0, ask_from: None });
        refusal.times += 1;
        let passes = error == ErrorName::HelperBusy && refusal.times < MAX_BUSY_ANSWERS;
        refusal.ask_from = passes.then(|| Instant::now() + self.ask_again_after);
        !passes
    }

    pub(super) fn is_for_good(&self, key: &AudioKey) -> bool {
        self.by_key.get(key).is_some_and(|refusal| refusal.ask_from.is_none())
    }

    /// Refused for good, or a moment ago.
    pub(super) fn holds(&self, key: &AudioKey) -> bool {
        self.by_key.get(key).is_some_and(|refusal| refusal.ask_from.is_none_or(|from| Instant::now() < from))
    }

    pub(super) fn for_good_in(&self, document_id: &DocumentId) -> HashSet<AudioKey> {
        self.by_key.keys().filter(|key| key.document_id == *document_id && self.is_for_good(key)).cloned().collect()
    }

    pub(super) fn keep(&mut self, is_wanted: impl Fn(&AudioKey) -> bool) {
        self.by_key.retain(|key, _| is_wanted(key));
    }
}
