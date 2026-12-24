use axum::Json;
use axum::extract::{Path, State};
use lectrice_app::UseCase;
use lectrice_app::documents::SearchDocumentArgs;
use lectrice_domain::{DocumentId, SearchPage};
use serde::Deserialize;

use super::extract::{CancelOnDrop, ValidJson, run_blocking};
use crate::context::Ctx;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchBody {
    query: String,
    #[serde(default)]
    offset: usize,
}

/// `POST /api/documents/{id}/search` with `{ query, offset? }` → `{ total, items: [{ sentenceId, pageIndex, before, match, after }], notes }`, 100
/// at a time. `notes` has the same for the notes at bookmarks, all with the first page. The words are in the body, because addresses end up in logs. Cancelled as an import is, by the next letter typed.
pub async fn search_document(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    Path(id): Path<String>,
    ValidJson(body): ValidJson<SearchBody>,
) -> Result<Json<SearchPage>, ApiError> {
    let args = SearchDocumentArgs { id: DocumentId::parse(&id)?, query: body.query, offset: body.offset };
    let documents = state.services.documents.clone();
    let running = state.running.start(&ctx);
    let _cancel_on_disconnect = CancelOnDrop(ctx.cancellation.clone());
    let page = run_blocking(move || {
        let _running = running;
        documents.search.run(&ctx, args)
    })
    .await?;
    Ok(Json(page))
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, Request, StatusCode};
    use serde_json::json;

    use crate::test_support::{TestApp, error_name, put_json};

    fn post(path: &str, body: &str) -> Request<axum::body::Body> {
        let mut request = put_json(path, body);
        *request.method_mut() = Method::POST;
        request
    }

    #[tokio::test]
    async fn words_are_found_with_the_text_around_them() {
        let app = TestApp::new();
        let path = format!("/api/documents/{}/search", app.import_book().await);

        let found = app.json(post(&path, r#"{ "query": "two" }"#)).await;

        let item = json!({ "sentenceId": 2, "pageIndex": 1, "before": "One. ", "match": "Two", "after": "." });
        assert_eq!(found, (StatusCode::OK, json!({ "total": 1, "items": [item], "notes": [] })));
        let next = app.json(post(&path, r#"{ "query": "two", "offset": 1 }"#)).await;
        assert_eq!(next.1, json!({ "total": 1, "items": [], "notes": [] }));

        app.json(put_json(&path.replace("search", "bookmarks/1"), r#"{ "note": "Two\nbirds" }"#)).await;
        let note = json!({ "sentenceId": 1, "pageIndex": 1, "before": "", "match": "Two birds", "after": "" });
        let found = app.json(post(&path, r#"{ "query": "two birds" }"#)).await;
        assert_eq!(found.1, json!({ "total": 0, "items": [], "notes": [note] }));
    }

    #[tokio::test]
    async fn wrong_searches_get_registry_errors() {
        let app = TestApp::new();
        let path = format!("/api/documents/{}/search", app.import_book().await);
        for (path, body, name) in [
            (path.as_str(), "{}", "RequestInvalid"),
            (&path, r#""two""#, "RequestInvalid"),
            (&path, r#"{ "query": "two", "offset": -1 }"#, "RequestInvalid"),
            (&format!("/api/documents/{}/search", "0".repeat(64)), r#"{ "query": "two" }"#, "DocumentNotFound"),
        ] {
            assert_eq!(error_name(&app.json(post(path, body)).await.1), name, "{body}");
        }
    }
}
