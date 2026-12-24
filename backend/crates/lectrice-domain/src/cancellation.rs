use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::{AppError, AppResult, ErrorName};

/// A flag shared between the caller and the work done for it: set once the caller has given up.
#[derive(Debug, Clone, Default)]
pub struct Cancellation(Arc<Signal>);

#[derive(Debug, Default)]
struct Signal {
    is_set: AtomicBool,
    parent: Option<Cancellation>,
}

impl Cancellation {
    /// For a part of the work that can be given up by itself: it is cancelled with this one, but not the other way round.
    pub fn child(&self) -> Self {
        Self(Arc::new(Signal { is_set: AtomicBool::new(false), parent: Some(self.clone()) }))
    }

    pub fn cancel(&self) {
        self.0.is_set.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.is_set.load(Ordering::SeqCst) || self.0.parent.as_ref().is_some_and(Self::is_cancelled)
    }

    /// Fails with `RequestCancelled` once the caller has given up.
    pub fn check(&self) -> AppResult<()> {
        if self.is_cancelled() { Err(AppError::new(ErrorName::RequestCancelled).with_detail("the caller gave up")) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_copy_of_the_signal_is_cancelled_together() {
        let caller = Cancellation::default();
        let work = caller.clone();
        assert!(work.check().is_ok());

        caller.cancel();
        caller.cancel();

        assert_eq!(work.check().unwrap_err().primary(), ErrorName::RequestCancelled);
        assert!(!Cancellation::default().is_cancelled());
    }

    #[test]
    fn a_part_ends_with_the_whole_but_not_the_whole_with_a_part() {
        let whole = Cancellation::default();
        let (part, other) = (whole.child(), whole.child());
        part.cancel();
        assert!(part.is_cancelled() && !whole.is_cancelled() && !other.is_cancelled());
        whole.cancel();
        assert!(other.is_cancelled());
    }
}
