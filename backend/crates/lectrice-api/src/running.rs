//! The requests a page may cancel by the id it gave them (`x-request-id`): openings, searches, page pictures and sounds. A dropped
//! connection cancels its request, too, but the desktop's bridge has no connection to drop.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lectrice_app::{Cancellation, RequestContext};
use tokio::sync::watch;

/// A cancel can overtake the large request it is for; so many ids are kept for requests that haven't come yet.
const MAX_EARLY_CANCELS: usize = 32;
/// How long a cancel waits for the work to end, so that its answer means that nothing is left of it.
const END_TIMEOUT: Duration = Duration::from_secs(10);

/// Kept when the services (and the router) are built again, so a cancel still finds the work of the old ones.
#[derive(Clone, Default)]
pub struct RunningRequests(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    running: HashMap<String, Running>,
    cancelled_early: VecDeque<String>,
}

struct Running {
    cancellation: Cancellation,
    ended: watch::Receiver<()>,
}

impl RunningRequests {
    /// The request can be cancelled until the guard is dropped: it goes where the work runs.
    pub(crate) fn start(&self, ctx: &RequestContext) -> RunningGuard {
        let (end, ended) = watch::channel(());
        let mut state = self.lock();
        if let Some(index) = state.cancelled_early.iter().position(|id| *id == ctx.request_id) {
            state.cancelled_early.remove(index);
            ctx.cancellation.cancel();
        }
        state.running.insert(ctx.request_id.clone(), Running { cancellation: ctx.cancellation.clone(), ended });
        RunningGuard { requests: self.clone(), request_id: ctx.request_id.clone(), _end: end }
    }

    pub(crate) async fn cancel(&self, request_id: &str) {
        let Some(mut ended) = self.cancel_now(request_id) else { return };
        // Nothing is ever sent: it resolves once the guard is gone.
        let _ = tokio::time::timeout(END_TIMEOUT, ended.changed()).await;
    }

    fn cancel_now(&self, request_id: &str) -> Option<watch::Receiver<()>> {
        let mut state = self.lock();
        if let Some(running) = state.running.get(request_id) {
            running.cancellation.cancel();
            return Some(running.ended.clone());
        }
        if state.cancelled_early.len() == MAX_EARLY_CANCELS {
            state.cancelled_early.pop_front();
        }
        state.cancelled_early.push_back(request_id.to_string());
        None
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) struct RunningGuard {
    requests: RunningRequests,
    request_id: String,
    _end: watch::Sender<()>,
}

impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.requests.lock().running.remove(&self.request_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_cancel_answers_once_the_work_has_ended() {
        let requests = RunningRequests::default();
        let ctx = RequestContext::new("import-1");
        let guard = requests.start(&ctx);
        let cancel = tokio::spawn({
            let requests = requests.clone();
            async move { requests.cancel("import-1").await }
        });
        while !ctx.cancellation.is_cancelled() {
            tokio::task::yield_now().await;
        }
        assert!(!cancel.is_finished());

        drop(guard);

        cancel.await.unwrap();
        assert!(requests.lock().running.is_empty());
    }

    #[tokio::test]
    async fn a_cancel_that_comes_before_its_request_still_counts() {
        let requests = RunningRequests::default();
        requests.cancel("late").await;
        for id in 0..MAX_EARLY_CANCELS - 1 {
            requests.cancel(&id.to_string()).await;
        }

        let (late, other) = (RequestContext::new("late"), RequestContext::new("other"));
        let _guards = (requests.start(&late), requests.start(&other));

        assert!(late.cancellation.is_cancelled() && !other.cancellation.is_cancelled());
        assert_eq!(requests.lock().cancelled_early.len(), MAX_EARLY_CANCELS - 1);
    }
}
