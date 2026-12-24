//! One JSON object per line (spec §9). Log ids, counts, durations, writes and errors, never book content.

use axum::http::Request;
use tracing::Span;
use tracing_subscriber::EnvFilter;

use crate::context::REQUEST_ID_HEADER;

const DEFAULT_LOG_FILTER: &str = "info";

/// `RUST_LOG` overrides the filter.
pub fn init() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER));
    tracing_subscriber::fmt().json().flatten_event(true).with_current_span(true).with_span_list(false).with_env_filter(filter).init();
}

/// The HTTP request span: method, path (no query, headers or body) and request id.
pub fn request_span<B>(request: &Request<B>) -> Span {
    let request_id = request.headers().get(REQUEST_ID_HEADER).and_then(|value| value.to_str().ok()).unwrap_or_default();
    tracing::info_span!("request", method = %request.method(), path = request.uri().path(), request_id)
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};

    use axum::http::Method;
    use tracing_subscriber::filter::LevelFilter;

    use crate::test_support::{TestApp, get, put_json};

    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl Write for Log {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The services run on threads of their own, so the whole test process logs here, and all of it.
    #[tokio::test]
    async fn notes_and_searched_words_stay_out_of_the_log() {
        let log = Log::default();
        let writer = log.clone();
        tracing_subscriber::fmt().with_max_level(LevelFilter::TRACE).with_writer(move || writer.clone()).init();
        let app = TestApp::new();
        let book = format!("/api/documents/{}", app.import_book().await);
        let search = |body: &str| {
            let mut request = put_json(&format!("{book}/search"), body);
            *request.method_mut() = Method::POST;
            request
        };

        let (_, noted) = app.json(put_json(&format!("{book}/bookmarks/1"), r#"{ "note": "zanzibar\nat noon" }"#)).await;
        assert_eq!(noted["note"], "zanzibar\nat noon");
        assert_eq!(app.json(search(r#"{ "query": "Zanzibar" }"#)).await.1["notes"].as_array().map(Vec::len), Some(1));
        for wrong in [put_json(&format!("{book}/bookmarks/1"), r#"{ "zanzibar": 1 }"#), put_json(&format!("{book}/bookmarks/999"), r#"{ "note": "zanzibar" }"#)]
        {
            assert!(app.json(wrong).await.0.is_client_error());
        }
        assert!(app.json(search(r#"{ "query": "zanzibar", "offset": "zanzibar" }"#)).await.0.is_client_error());
        app.json(get(&format!("{book}/bookmarks"))).await;

        let written = String::from_utf8_lossy(&log.0.lock().unwrap()).to_lowercase();
        assert!(["bookmark saved", "document searched", "bookmarks listed"].iter().all(|line| written.contains(line)));
        assert!(!written.contains("zanzibar"));
    }
}
