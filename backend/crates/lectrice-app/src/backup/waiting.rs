use std::sync::Arc;

use lectrice_domain::{AppResult, WaitingPlaces};
use tracing::info;

use crate::{RequestContext, UseCase};

/// How many books of restored backups wait for their PDF. They go into every new backup, with their titles.
pub struct CountWaitingPlaces {
    waiting: Arc<dyn WaitingPlaces>,
}

impl CountWaitingPlaces {
    pub fn new(waiting: Arc<dyn WaitingPlaces>) -> Self {
        Self { waiting }
    }
}

impl UseCase for CountWaitingPlaces {
    const NAME: &'static str = "CountWaitingPlaces";
    type Args = ();
    type Output = usize;

    fn run(&self, ctx: &RequestContext, (): ()) -> AppResult<usize> {
        let books = self.waiting.all()?.len();
        info!(service = Self::NAME, request_id = %ctx.request_id, books, "waiting places counted");
        Ok(books)
    }
}

/// Deletes what waits, for good, and returns how many books that was. The books in the library keep everything.
pub struct ForgetWaitingPlaces {
    waiting: Arc<dyn WaitingPlaces>,
}

impl ForgetWaitingPlaces {
    pub fn new(waiting: Arc<dyn WaitingPlaces>) -> Self {
        Self { waiting }
    }
}

impl UseCase for ForgetWaitingPlaces {
    const NAME: &'static str = "ForgetWaitingPlaces";
    type Args = ();
    type Output = usize;

    fn run(&self, ctx: &RequestContext, (): ()) -> AppResult<usize> {
        let books = self.waiting.forget_all()?;
        info!(service = Self::NAME, request_id = %ctx.request_id, books, "waiting places deleted");
        Ok(books)
    }
}
