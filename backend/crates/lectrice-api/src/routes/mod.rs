//! Route table (spec §7). Each feature file holds its input DTOs (with validation), presenters and thin
//! controllers.

mod audio;
mod bookmarks;
mod corrections;
mod documents;
mod exports;
mod extract;
mod health;
mod page_images;
mod requests;
mod search;
mod voices;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{Method, Uri};
use axum::routing::{delete, get, post, put};
use lectrice_domain::{AppError, ErrorName};

pub use audio::PAUSE_MS_HEADER;

use crate::error::ApiError;
use crate::running::RunningRequests;
use crate::state::AppState;

pub const HEALTH_PATH: &str = "/api/health";
pub const VOICES_PATH: &str = "/api/voices";
pub const VOICE_SAMPLE_PATH: &str = "/api/voices/{voiceId}/sample";
pub const CORRECTIONS_PATH: &str = "/api/corrections";
pub const CORRECTION_PATH: &str = "/api/corrections/{correctionId}";
/// Everything under it only needs `AppState::running`: see [`cancel_routes`].
pub const REQUESTS_PREFIX: &str = "/api/requests/";
pub const REQUEST_PATH: &str = "/api/requests/{requestId}";
pub const DOCUMENTS_PATH: &str = "/api/documents";
/// Neither is ever an id: those have 64 digits.
pub const FIND_DOCUMENTS_PATH: &str = "/api/documents/find";
pub const DAMAGED_DOCUMENTS_PATH: &str = "/api/documents/damaged";
pub const DOCUMENT_PATH: &str = "/api/documents/{id}";
pub const DOCUMENT_SUMMARY_PATH: &str = "/api/documents/{id}/summary";
pub const IMAGE_PATH: &str = "/api/documents/{id}/images/{imageId}";
pub const PAGE_IMAGE_PATH: &str = "/api/documents/{id}/pages/{pageIndex}/image";
pub const POSITION_PATH: &str = "/api/documents/{id}/position";
pub const TITLE_PATH: &str = "/api/documents/{id}/title";
pub const BOOKMARKS_PATH: &str = "/api/documents/{id}/bookmarks";
pub const BOOKMARK_PATH: &str = "/api/documents/{id}/bookmarks/{sentenceId}";
pub const SEARCH_PATH: &str = "/api/documents/{id}/search";
pub const SENTENCE_AUDIO_PATH: &str = "/api/documents/{id}/sentences/{sentenceId}/audio";
pub const READ_AHEAD_PATH: &str = "/api/documents/{id}/read-ahead";
pub const DOCUMENT_EXPORTS_PATH: &str = "/api/documents/{id}/exports";
pub const EXPORT_PATH: &str = "/api/exports/{exportId}";
pub const EXPORT_PAUSE_PATH: &str = "/api/exports/{exportId}/pause";
pub const EXPORT_RESUME_PATH: &str = "/api/exports/{exportId}/resume";
pub const EXPORT_FILE_PATH: &str = "/api/exports/{exportId}/file";

pub fn routes() -> Router<AppState> {
    // The upload controller enforces `upload.max_mb` itself, so the error has the registry shape.
    let documents = get(documents::list_documents).post(documents::import_pdf).layer(DefaultBodyLimit::disable());
    Router::new()
        .route(HEALTH_PATH, get(health::get_health))
        .route(VOICES_PATH, get(voices::list_voices))
        .route(VOICE_SAMPLE_PATH, get(voices::get_voice_sample))
        .route(CORRECTIONS_PATH, get(corrections::list_corrections))
        .route(CORRECTION_PATH, put(corrections::switch_correction))
        .route(REQUEST_PATH, delete(requests::cancel_request))
        .route(DOCUMENTS_PATH, documents)
        .route(FIND_DOCUMENTS_PATH, post(documents::find_documents))
        .route(DAMAGED_DOCUMENTS_PATH, get(documents::list_damaged))
        .route(DOCUMENT_PATH, get(documents::get_document).delete(documents::remove_document))
        .route(DOCUMENT_SUMMARY_PATH, get(documents::get_summary))
        .route(IMAGE_PATH, get(documents::get_image))
        .route(PAGE_IMAGE_PATH, get(page_images::get_page_image))
        .route(POSITION_PATH, put(documents::save_position))
        .route(TITLE_PATH, put(documents::rename_document))
        .route(BOOKMARKS_PATH, get(bookmarks::list_bookmarks))
        .route(BOOKMARK_PATH, put(bookmarks::set_bookmark).delete(bookmarks::delete_bookmark))
        .route(SEARCH_PATH, post(search::search_document))
        .route(SENTENCE_AUDIO_PATH, get(audio::get_sentence_audio))
        .route(READ_AHEAD_PATH, delete(audio::stop_read_ahead))
        .route(DOCUMENT_EXPORTS_PATH, get(exports::list_exports).post(exports::start_export))
        .route(EXPORT_PATH, get(exports::get_export).delete(exports::cancel_export))
        .route(EXPORT_PAUSE_PATH, post(exports::pause_export))
        .route(EXPORT_RESUME_PATH, post(exports::resume_export))
        .route(EXPORT_FILE_PATH, get(exports::download_export))
        .fallback(route_not_found)
        // Last: it only covers the routes added before it.
        .method_not_allowed_fallback(method_not_allowed)
}

/// Only the cancelling of requests, for a shell that must be able to cancel while the services behind the other routes are
/// being built again.
pub fn cancel_routes(running: RunningRequests) -> Router {
    Router::new().route(REQUEST_PATH, delete(requests::cancel_request)).with_state(running)
}

/// Unknown paths get the registry's error shape (spec §7), not axum's empty 404.
async fn route_not_found(method: Method, uri: Uri) -> ApiError {
    ApiError(AppError::new(ErrorName::RouteNotFound).with_detail(format!("{method} {}", uri.path())))
}

/// A known path with a method it doesn't accept: the registry's 405 instead of axum's empty one.
async fn method_not_allowed(method: Method, uri: Uri) -> ApiError {
    ApiError(AppError::new(ErrorName::MethodNotAllowed).with_detail(format!("{method} {}", uri.path())))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};

    use super::*;
    use crate::test_support::{TestApp, error_name, get};

    #[tokio::test]
    async fn an_unknown_path_is_route_not_found_in_the_error_shape() {
        for path in ["/api/nope", "/", "/api/documents/abc/unknown"] {
            let (status, body) = TestApp::new().json(get(path)).await;
            assert_eq!((status, error_name(&body)), (StatusCode::NOT_FOUND, "RouteNotFound"), "{path}");
            assert_eq!(body["error"]["code"], 1006);
        }
    }

    #[tokio::test]
    async fn a_wrong_method_is_method_not_allowed_in_the_error_shape() {
        let request = Request::builder().method(Method::DELETE).uri(HEALTH_PATH).body(Body::empty()).unwrap();
        let (status, body) = TestApp::new().json(request).await;
        assert_eq!((status, error_name(&body)), (StatusCode::METHOD_NOT_ALLOWED, "MethodNotAllowed"));
        assert_eq!(body["error"]["code"], 1007);
    }
}
