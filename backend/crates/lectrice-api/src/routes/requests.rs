use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::extract::invalid;
use crate::error::ApiError;
use crate::running::RunningRequests;

/// A UUID with room to spare; the ids of cancelled requests are kept for a while.
const MAX_ID_LENGTH: usize = 64;

/// `DELETE /api/requests/{requestId}` → 204: cancels the import, opening, search, page picture or sound that was asked for with this `x-request-id`.
/// Answers once it has ended, also when it had ended before.
pub async fn cancel_request(State(running): State<RunningRequests>, Path(request_id): Path<String>) -> Result<StatusCode, ApiError> {
    if request_id.len() > MAX_ID_LENGTH {
        return Err(invalid(format!("a request id has at most {MAX_ID_LENGTH} characters")));
    }
    running.cancel(&request_id).await;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::body::Body;
    use axum::http::{HeaderValue, Request, StatusCode};

    use crate::context::REQUEST_ID_HEADER;
    use crate::test_support::{ENDLESS_PDF_BYTES, TestApp, error_name, get, upload};

    fn cancel(id: &str) -> Request<Body> {
        Request::builder().method("DELETE").uri(format!("/api/requests/{id}")).body(Body::empty()).unwrap()
    }

    fn endless_import(id: &'static str) -> Request<Body> {
        let mut request = upload("Book.pdf", ENDLESS_PDF_BYTES);
        request.headers_mut().insert(REQUEST_ID_HEADER, HeaderValue::from_static(id));
        request
    }

    async fn assert_library_is_empty(app: &TestApp) {
        assert_eq!(app.json(get(crate::routes::DOCUMENTS_PATH)).await.1["total"], 0);
        let library = app.data_dir.path().join("library");
        assert!(!library.exists() || std::fs::read_dir(library).unwrap().next().is_none());
    }

    #[tokio::test]
    async fn an_import_is_cancelled_by_its_request_id() {
        let app = TestApp::new();
        let (import, cancelled) = tokio::join!(app.json(endless_import("import-1")), async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            app.send(cancel("import-1")).await.0
        });

        assert_eq!((import.0.as_u16(), error_name(&import.1)), (499, "RequestCancelled"));
        assert_eq!(cancelled, StatusCode::NO_CONTENT);
        assert_library_is_empty(&app).await;
        assert_eq!(app.send(cancel("import-1")).await.0, StatusCode::NO_CONTENT, "again, after it ended");
        assert_eq!(app.send(cancel(&"x".repeat(65))).await.0, StatusCode::BAD_REQUEST);
    }

    /// axum drops the request when the connection is lost.
    #[tokio::test]
    async fn a_lost_connection_cancels_the_import() {
        let app = TestApp::new();
        assert!(tokio::time::timeout(Duration::from_millis(50), app.json(endless_import("import-2"))).await.is_err());

        // Another import of the same file only gets its turn once the first has ended.
        app.send(cancel("import-3")).await;
        let (status, _) = tokio::time::timeout(Duration::from_secs(5), app.json(endless_import("import-3"))).await.expect("the first import ended");

        assert_eq!(status.as_u16(), 499);
        assert_library_is_empty(&app).await;
    }

    #[tokio::test]
    async fn closing_the_app_cancels_what_runs() {
        let app = TestApp::new();
        let documents = app.state.services.documents.clone();
        let (import, ()) = tokio::join!(app.json(endless_import("import-4")), async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            tokio::task::spawn_blocking(move || documents.stop_openings()).await.unwrap();
        });
        assert_eq!(import.0.as_u16(), 499);
        assert_library_is_empty(&app).await;
    }
}
