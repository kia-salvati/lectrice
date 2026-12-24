use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use lectrice_app::UseCase;
use lectrice_app::documents::{GetPageImageArgs, PageImageSize};
use lectrice_domain::{AppError, AppResult, DocumentId, ErrorName};
use serde::Deserialize;

use super::extract::{CancelOnDrop, ValidQuery, run_blocking};
use crate::context::Ctx;
use crate::error::ApiError;
use crate::state::AppState;

/// Pages are drawn anew each time and never written to disk, by the browser neither.
const CACHE_CONTROL: &str = "no-store";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageImageQuery {
    #[serde(default)]
    size: SizeDto,
}

#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum SizeDto {
    #[default]
    Fit,
    Zoom,
}

impl From<SizeDto> for PageImageSize {
    fn from(size: SizeDto) -> Self {
        match size {
            SizeDto::Fit => Self::Fit,
            SizeDto::Zoom => Self::Zoom,
        }
    }
}

/// What isn't a page number can't name a page.
fn page_index(raw: &str) -> AppResult<u32> {
    raw.parse().map_err(|_| AppError::new(ErrorName::PageNotFound).with_detail("the page index is not a number"))
}

/// `GET /api/documents/{id}/pages/{pageIndex}/image?size=fit|zoom`: a page of the original PDF, from 1. It waits while another PDF is
/// read, for minutes at worst, and can be cancelled as an import can.
pub async fn get_page_image(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    Path((id, raw_page)): Path<(String, String)>,
    ValidQuery(query): ValidQuery<PageImageQuery>,
) -> Result<Response, ApiError> {
    let args = GetPageImageArgs { document_id: DocumentId::parse(&id)?, page_index: page_index(&raw_page)?, size: query.size.into() };
    let documents = state.services.documents.clone();
    let running = state.running.start(&ctx);
    let _cancel_on_disconnect = CancelOnDrop(ctx.cancellation.clone());
    let image = run_blocking(move || {
        let _running = running;
        documents.page_image.run(&ctx, args)
    })
    .await?;
    let headers = [(header::CONTENT_TYPE, image.id.format().mime_type()), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::CACHE_CONTROL, CACHE_CONTROL)];
    Ok((headers, image.bytes).into_response())
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use crate::test_support::{ENDLESS_PAGE, TestApp, error_name, get};

    fn path(id: &str, page: &str) -> String {
        format!("/api/documents/{id}/pages/{page}/image")
    }

    #[tokio::test]
    async fn a_page_is_a_picture_that_nobody_keeps() {
        let app = TestApp::new();
        let id = app.import_book().await;

        for (query, side) in [("", "1440"), ("?size=fit", "1440"), ("?size=zoom", "2400")] {
            let (status, headers, body) = app.send(get(&format!("{}{query}", path(&id, "1")))).await;
            assert_eq!((status, body.as_ref()), (StatusCode::OK, format!("page 1 at {side}").as_bytes()));
            assert_eq!((&headers["content-type"], &headers["cache-control"]), (&"image/png".parse().unwrap(), &"no-store".parse().unwrap()));
            assert_eq!(headers["x-content-type-options"], "nosniff");
        }
    }

    #[tokio::test]
    async fn pages_that_are_not_there_have_a_name() {
        let app = TestApp::new();
        let id = app.import_book().await;

        for page in ["0", "3", "-1", "1.5", "one", "99999999999", "%2e%2e"] {
            let (status, body) = app.json(get(&path(&id, page))).await;
            assert_eq!((status, error_name(&body)), (StatusCode::NOT_FOUND, "PageNotFound"), "{page}");
            assert_eq!(body["error"]["code"], 1104);
        }
        let (status, body) = app.json(get(&path(&"0".repeat(64), "1"))).await;
        assert_eq!((status, error_name(&body)), (StatusCode::NOT_FOUND, "DocumentNotFound"));
        for query in ["?size=9000", "?width=100"] {
            let (status, body) = app.json(get(&format!("{}{query}", path(&id, "1")))).await;
            assert_eq!((status, error_name(&body)), (StatusCode::BAD_REQUEST, "RequestInvalid"), "{query}");
        }
    }

    #[tokio::test]
    async fn closing_the_viewer_ends_the_drawing() {
        let app = TestApp::new();
        let id = app.import_book().await;
        let request = |method: &str, path: &str| {
            axum::http::Request::builder().method(method).uri(path).header("x-request-id", "page-1").body(axum::body::Body::empty()).unwrap()
        };
        let drawing = app.json(request("GET", &path(&id, ENDLESS_PAGE)));

        let ((_, body), (status, _, _)) = tokio::join!(drawing, app.send(request("DELETE", "/api/requests/page-1")));

        assert_eq!((error_name(&body), status), ("RequestCancelled", StatusCode::NO_CONTENT));
    }
}
