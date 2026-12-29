//! Use cases, and their wiring (`services::assemble`) shared by every shell. Each service takes a `RequestContext`
//! first and its args second.

pub mod backup;
pub mod context;
pub mod corrections;
pub mod documents;
pub mod exports;
pub mod library;
pub mod services;
pub mod speech;
#[cfg(test)]
mod spoken_words_tests;
mod sync;
mod units;
pub mod use_case;

pub use context::{RequestContext, STARTUP_REQUEST_ID};
pub use lectrice_domain::Cancellation;
pub use use_case::UseCase;

/// The core's release version (the workspace version), for every shell to report.
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");
