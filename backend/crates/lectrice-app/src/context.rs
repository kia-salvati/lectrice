use lectrice_domain::Cancellation;

/// The request id of the calls a shell or the core makes on its own while starting.
pub const STARTUP_REQUEST_ID: &str = "startup";

/// Per-call data every service receives first. Carries no book content.
#[derive(Debug, Clone)]
pub struct RequestContext {
    pub request_id: String,
    /// Set when the caller has given up (e.g. the HTTP client disconnected). Services that wait may stop early.
    pub cancellation: Cancellation,
}

impl RequestContext {
    pub fn new(request_id: impl Into<String>) -> Self {
        Self::cancellable(request_id, Cancellation::default())
    }

    /// `cancellation` is the caller's own signal.
    pub fn cancellable(request_id: impl Into<String>, cancellation: Cancellation) -> Self {
        Self { request_id: request_id.into(), cancellation }
    }
}
