use std::collections::HashMap;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lectrice_domain::{AppResult, Cancellation, DocumentId, ErrorName};
use tracing::{info, warn};

use crate::sync::lock;

const NAME: &str = "Openings";
/// How often a caller that waits for its document looks whether it was given up.
const WAIT_TICK: Duration = Duration::from_millis(50);
/// A cancelled opening ends at its next check point, far sooner than this.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// The documents that are being imported, cleaned again, backed up, restored or deleted. One caller at a time works on a document, so what
/// a cancelled opening deletes is never another caller's. A shell makes one and keeps it when it assembles its services again.
#[derive(Default)]
pub struct Openings {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    running: HashMap<DocumentId, Cancellation>,
    is_stopped: bool,
}

impl Openings {
    /// The caller has the document to itself until the guard is dropped. Waits for the caller before it; fails with
    /// `RequestCancelled` when this one gives up meanwhile, or when the app is closing.
    pub(crate) fn enter(&self, id: &DocumentId, cancellation: &Cancellation) -> AppResult<Opening<'_>> {
        let mut state = lock(&self.state);
        loop {
            if state.is_stopped {
                cancellation.cancel();
            }
            cancellation.check()?;
            if !state.running.contains_key(id) {
                let cancellation = cancellation.child();
                state.running.insert(id.clone(), cancellation.clone());
                return Ok(Opening { openings: self, id: id.clone(), cancellation });
            }
            state = self.changed.wait_timeout(state, WAIT_TICK).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// Nobody needs the work on this document any more: cancels what listens to its [`Opening::cancellation`], and nothing else its caller
    /// does. Doesn't wait until it has ended.
    pub(crate) fn cancel(&self, id: &DocumentId) -> bool {
        lock(&self.state).running.get(id).inspect(|running| running.cancel()).is_some()
    }

    /// The app is closing: cancels every opening, lets no other start, and waits a moment until they have cleaned up.
    pub fn stop(&self) {
        let started = Instant::now();
        let mut state = lock(&self.state);
        state.is_stopped = true;
        let running = state.running.len();
        state.running.values().for_each(Cancellation::cancel);
        while !state.running.is_empty() {
            if started.elapsed() >= STOP_TIMEOUT {
                warn!(service = NAME, running = state.running.len(), "an opening goes on although the app is closing");
                return;
            }
            state = self.changed.wait_timeout(state, WAIT_TICK).unwrap_or_else(PoisonError::into_inner).0;
        }
        info!(service = NAME, running, stop_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX), "openings stopped");
    }
}

pub(crate) struct Opening<'a> {
    openings: &'a Openings,
    id: DocumentId,
    cancellation: Cancellation,
}

impl Opening<'_> {
    /// For the work on this document alone: cancelled when the caller gives up, when the document is removed and when the app closes.
    pub fn cancellation(&self) -> &Cancellation {
        &self.cancellation
    }
}

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        lock(&self.openings.state).running.remove(&self.id);
        self.openings.changed.notify_all();
    }
}

/// The result of saving something that goes with opening a book. Reading a book needs no room: on a disk that takes nothing it opens all
/// the same, and only that is lost.
pub(crate) fn opens_without_room(id: &DocumentId, saved: AppResult<()>) -> AppResult<()> {
    match saved {
        Err(error) if error.is(ErrorName::StorageFailed) => {
            warn!(service = NAME, doc_id = %id, error = %error, "the disk takes nothing, the book opens all the same");
            Ok(())
        }
        saved => saved,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::documents::fakes::id_for;

    #[test]
    fn a_document_has_one_caller_at_a_time_and_others_are_free() {
        let openings = Openings::default();
        let first = openings.enter(&id_for(1), &Cancellation::default()).unwrap();
        assert!(openings.enter(&id_for(2), &Cancellation::default()).is_ok());

        std::thread::scope(|scope| {
            let second = scope.spawn(|| openings.enter(&id_for(1), &Cancellation::default()).is_ok());
            std::thread::sleep(WAIT_TICK * 2);
            assert!(!second.is_finished());
            drop(first);
            assert!(second.join().unwrap());
        });
    }

    #[test]
    fn a_caller_that_waits_can_give_up() {
        let openings = Openings::default();
        let _first = openings.enter(&id_for(1), &Cancellation::default()).unwrap();
        let cancellation = Cancellation::default();
        std::thread::scope(|scope| {
            let second = scope.spawn(|| openings.enter(&id_for(1), &cancellation).map(drop));
            cancellation.cancel();
            assert_eq!(second.join().unwrap().unwrap_err().primary(), ErrorName::RequestCancelled);
        });
    }

    #[test]
    fn cancelling_one_document_leaves_its_callers_other_work_alone() {
        let openings = Openings::default();
        let caller = Cancellation::default();
        let (first, second) = (openings.enter(&id_for(1), &caller).unwrap(), openings.enter(&id_for(2), &caller).unwrap());

        assert!(openings.cancel(&id_for(1)) && !openings.cancel(&id_for(3)));

        assert!(first.cancellation().is_cancelled() && !second.cancellation().is_cancelled() && !caller.is_cancelled());
        caller.cancel();
        assert!(second.cancellation().is_cancelled());
    }

    #[test]
    fn stopping_cancels_what_runs_waits_for_it_and_lets_nothing_new_in() {
        let openings = Arc::new(Openings::default());
        std::thread::scope(|scope| {
            let guard = openings.enter(&id_for(1), &Cancellation::default()).unwrap();
            let stopping = scope.spawn(|| openings.stop());
            while !guard.cancellation().is_cancelled() {
                std::thread::yield_now();
            }
            assert!(!stopping.is_finished(), "it waits until the opening has cleaned up");
            drop(guard);
            stopping.join().unwrap();
        });
        assert_eq!(openings.enter(&id_for(2), &Cancellation::default()).err().unwrap().primary(), ErrorName::RequestCancelled);
    }
}
