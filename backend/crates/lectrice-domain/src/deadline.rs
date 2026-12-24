use std::time::{Duration, Instant};

use crate::cancellation::Cancellation;
use crate::error::{AppError, AppResult, ErrorName};

/// When work on a PDF has to end. A PDF is untrusted input: its size says little about the work it makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deadline {
    /// `None` when the time is so far off that the clock can't hold it.
    at: Option<Instant>,
}

impl Deadline {
    pub fn after(duration: Duration) -> Self {
        Self { at: Instant::now().checked_add(duration) }
    }

    pub const fn never() -> Self {
        Self { at: None }
    }

    pub fn is_over(&self) -> bool {
        self.at.is_some_and(|at| Instant::now() >= at)
    }

    /// Fails with `PdfTooComplex` once the time is over.
    pub fn check(&self) -> AppResult<()> {
        if self.is_over() { Err(AppError::new(ErrorName::PdfTooComplex).with_detail("the import ran out of time")) } else { Ok(()) }
    }
}

/// What ends work on a PDF before it is done: its time, or a caller that gave up. Every step that goes through a whole document looks at
/// them again and again until the document is ready.
#[derive(Debug, Clone, Copy)]
pub struct WorkLimits<'a> {
    pub deadline: &'a Deadline,
    pub cancellation: &'a Cancellation,
}

impl WorkLimits<'_> {
    pub fn check(&self) -> AppResult<()> {
        self.cancellation.check()?;
        self.deadline.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deadline_ends_the_work_with_a_named_error() {
        assert!(Deadline::never().check().is_ok() && Deadline::after(Duration::from_secs(60)).check().is_ok());
        assert!(Deadline::after(Duration::MAX).check().is_ok());
        assert_eq!(Deadline::after(Duration::ZERO).check().unwrap_err().primary(), ErrorName::PdfTooComplex);
    }

    #[test]
    fn work_ends_for_a_caller_that_gave_up_and_at_its_deadline() {
        let (over, cancelled) = (Deadline::after(Duration::ZERO), Cancellation::default());
        cancelled.cancel();
        let reason = |deadline: &Deadline, cancellation: &Cancellation| WorkLimits { deadline, cancellation }.check().err().map(|error| error.primary());
        assert_eq!(reason(&Deadline::never(), &Cancellation::default()), None);
        assert_eq!(reason(&over, &Cancellation::default()), Some(ErrorName::PdfTooComplex));
        assert_eq!(reason(&over, &cancelled), Some(ErrorName::RequestCancelled));
    }
}
