use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lectrice_app::UseCase;
use lectrice_app::documents::{DeleteBookmarkArgs, SetBookmarkArgs};
use lectrice_domain::{Bookmark, DocumentId};
use serde::{Deserialize, Serialize};

use super::extract::{ValidJson, run_blocking, sentence_id};
use crate::context::Ctx;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkBody {
    /// `null` only marks the sentence, and a note that is there stays; an empty one takes the note away.
    #[serde(deserialize_with = "Option::deserialize")]
    note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BookmarkList {
    items: Vec<Bookmark>,
}

/// `GET /api/documents/{id}/bookmarks`, in the order of the book.
pub async fn list_bookmarks(State(state): State<AppState>, Ctx(ctx): Ctx, Path(id): Path<String>) -> Result<Json<BookmarkList>, ApiError> {
    let id = DocumentId::parse(&id)?;
    let documents = state.services.documents.clone();
    let items = run_blocking(move || documents.list_bookmarks.run(&ctx, id)).await?;
    Ok(Json(BookmarkList { items }))
}

/// `PUT /api/documents/{id}/bookmarks/{sentenceId}` with `{ note: string | null }`: adds the bookmark, or gives it the note that is written, and
/// answers with it as it is kept.
pub async fn set_bookmark(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    Path((id, sentence)): Path<(String, String)>,
    ValidJson(body): ValidJson<BookmarkBody>,
) -> Result<Json<Bookmark>, ApiError> {
    let args = SetBookmarkArgs { id: DocumentId::parse(&id)?, sentence_id: sentence_id(&sentence)?, note: body.note };
    let documents = state.services.documents.clone();
    Ok(Json(run_blocking(move || documents.set_bookmark.run(&ctx, args)).await?))
}

/// `DELETE /api/documents/{id}/bookmarks/{sentenceId}` → 204, also when there was none.
pub async fn delete_bookmark(State(state): State<AppState>, Ctx(ctx): Ctx, Path((id, sentence)): Path<(String, String)>) -> Result<StatusCode, ApiError> {
    let args = DeleteBookmarkArgs { id: DocumentId::parse(&id)?, sentence_id: sentence_id(&sentence)? };
    let documents = state.services.documents.clone();
    run_blocking(move || documents.delete_bookmark.run(&ctx, args)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::json;

    use crate::test_support::{TestApp, error_name, get, put_json, sentences};

    #[tokio::test]
    async fn bookmarks_are_set_listed_and_deleted() {
        let app = TestApp::new();
        let base = format!("/api/documents/{}/bookmarks", app.import_book().await);
        assert_eq!(app.json(get(&base)).await, (StatusCode::OK, json!({ "items": [] })));

        app.json(put_json(&format!("{base}/3"), r#"{ "note": null }"#)).await;
        let (status, noted) = app.json(put_json(&format!("{base}/1"), r#"{ "note": " The  Tides \r\n\u202erise " }"#)).await;
        assert_eq!((status, &noted["note"], &noted["sentenceId"]), (StatusCode::OK, &json!("The Tides\nrise"), &json!(1)), "as it is kept");
        assert!(noted["createdAt"].is_string() && noted["notedAt"].is_string());

        let (_, pressed) = app.json(put_json(&format!("{base}/1"), r#"{ "note": null }"#)).await;
        assert_eq!(pressed, noted, "a client that doesn't know of the note can't take it away");

        let (_, list) = app.json(get(&base)).await;
        assert_eq!((&list["items"][0], &list["items"][1]["sentenceId"]), (&noted, &json!(3)));
        assert!(list["items"][1].get("note").is_none() && list["items"][1].get("notedAt").is_none());
        let (_, emptied) = app.json(put_json(&format!("{base}/1"), r#"{ "note": "" }"#)).await;
        assert_eq!((emptied.get("note"), &emptied["createdAt"]), (None, &noted["createdAt"]), "only an empty note does");
        let delete = Request::builder().method("DELETE").uri(format!("{base}/1")).body(Body::empty()).unwrap();
        assert_eq!(app.send(delete).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.json(get(&base)).await.1["items"].as_array().map(Vec::len), Some(1));
    }

    #[tokio::test]
    async fn wrong_bookmarks_get_registry_errors() {
        let app = TestApp::new();
        let base = format!("/api/documents/{}/bookmarks", app.import_book().await);
        for (path, body, name) in [
            (format!("{base}/{}", sentences::COUNT), r#"{ "note": null }"#, "SentenceNotFound"),
            (format!("{base}/first"), r#"{ "note": null }"#, "SentenceNotFound"),
            (format!("{base}/1"), "{}", "RequestInvalid"),
            (format!("{base}/1"), r#"{ "name": null }"#, "RequestInvalid"),
            (format!("/api/documents/{}/bookmarks/1", "0".repeat(64)), r#"{ "note": null }"#, "DocumentNotFound"),
        ] {
            assert_eq!(error_name(&app.json(put_json(&path, body)).await.1), name, "{path}");
        }
    }
}
