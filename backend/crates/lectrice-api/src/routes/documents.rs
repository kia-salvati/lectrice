use axum::Json;
use axum::extract::multipart::{Field, MultipartError, MultipartRejection};
use axum::extract::{Multipart, Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use lectrice_app::UseCase;
use lectrice_app::documents::{
    DocumentOverview, FindDocumentsArgs, GetDocumentArgs, GetFigureImageArgs, ImportPdfArgs, ImportedPdf, OpenedDocument, SaveReadingPositionArgs,
};
use lectrice_app::library::{PurgeRemovedDocumentsArgs, RenameDocumentArgs};
use lectrice_domain::{AppError, DamagedBook, Document, DocumentId, DocumentSummary, ErrorName, ImageId, ListOptions, Page, SentenceId, Timestamp};
use serde::{Deserialize, Serialize};

use super::extract::{CancelOnDrop, ValidJson, ValidQuery, invalid, run_blocking};
use crate::context::Ctx;
use crate::error::ApiError;
use crate::state::AppState;

const IMAGE_CACHE_CONTROL: &str = "private, max-age=31536000, immutable";
const FILE_FIELD: &str = "file";

// ---- input DTOs ----

/// The `file` part of a multipart upload, read up to the size limit.
struct UploadDto {
    file_name: String,
    bytes: Vec<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListQuery {
    limit: Option<usize>,
    offset: Option<usize>,
}

impl ListQuery {
    fn validate(self) -> Result<ListOptions, ApiError> {
        let options = ListOptions { limit: self.limit, offset: self.offset };
        if !options.has_valid_limit() {
            return Err(invalid(format!("limit must be between 1 and {}", ListOptions::MAX_LIMIT)));
        }
        Ok(options)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindBody {
    query: String,
    limit: Option<usize>,
    offset: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PositionBody {
    sentence_id: u32,
    /// Whether the sentence was being read aloud; a page that doesn't say so only moved there.
    #[serde(default)]
    listened: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TitleBody {
    /// `null` is the PDF's own title. Leaving it out is a mistake, not a wish: hence not serde's default for an `Option`.
    #[serde(deserialize_with = "Option::deserialize")]
    title: Option<String>,
}

// ---- presenters ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResponse {
    document: DocumentSummary,
    already_in_library: bool,
}

/// 201 for a new document, 200 when it was already in the library.
fn present_import(imported: ImportedPdf) -> (StatusCode, Json<ImportResponse>) {
    let status = if imported.already_in_library { StatusCode::OK } else { StatusCode::CREATED };
    (status, Json(ImportResponse { document: imported.summary, already_in_library: imported.already_in_library }))
}

/// The §5 document plus `lastSentenceId` (null when never read) and `listenedAt` (null when the person only moved there).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedDocumentResponse {
    #[serde(flatten)]
    document: Document,
    last_sentence_id: Option<SentenceId>,
    listened_at: Option<Timestamp>,
}

fn present_opened(opened: OpenedDocument) -> Json<OpenedDocumentResponse> {
    Json(OpenedDocumentResponse { document: opened.document, last_sentence_id: opened.last_sentence_id, listened_at: opened.listened_at })
}

/// The summary as in the list, plus whether opening the book cleans it again first.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewResponse {
    #[serde(flatten)]
    summary: DocumentSummary,
    is_outdated: bool,
}

#[derive(Serialize)]
pub struct DamagedBooksResponse {
    items: Vec<DamagedBook>,
}

fn present_overview(overview: DocumentOverview) -> Json<OverviewResponse> {
    Json(OverviewResponse { summary: overview.summary, is_outdated: overview.is_outdated })
}

// ---- controllers ----

/// `POST /api/documents` (multipart, field `file`). Cancelled by `DELETE /api/requests/{requestId}` or a lost connection.
pub async fn import_pdf(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<(StatusCode, Json<ImportResponse>), ApiError> {
    let running = state.running.start(&ctx);
    let _cancel_on_disconnect = CancelOnDrop(ctx.cancellation.clone());
    let multipart = multipart.map_err(|rejection| AppError::new(ErrorName::UploadMissingFile).with_detail(rejection.body_text()))?;
    let upload = read_upload(multipart, state.upload_max_bytes).await?;
    let documents = state.services.documents.clone();
    let args = ImportPdfArgs { file_name: upload.file_name, bytes: upload.bytes };
    let imported = run_blocking(move || {
        let _running = running;
        documents.import_pdf.run(&ctx, args)
    })
    .await?;
    Ok(present_import(imported))
}

/// `GET /api/documents?limit=20&offset=0`
pub async fn list_documents(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    ValidQuery(query): ValidQuery<ListQuery>,
) -> Result<Json<Page<DocumentSummary>>, ApiError> {
    let options = query.validate()?;
    let documents = state.services.documents.clone();
    let page = run_blocking(move || documents.list_recent.run(&ctx, options)).await?;
    Ok(Json(page))
}

/// `POST /api/documents/find` with `{ query, limit?, offset? }` → the same page as the list, with only the books that have the words in their
/// name or file name. The words are in the body, because addresses end up in logs. Cancelled as an import is, by the next letter typed.
pub async fn find_documents(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    ValidJson(FindBody { query, limit, offset }): ValidJson<FindBody>,
) -> Result<Json<Page<DocumentSummary>>, ApiError> {
    let options = ListQuery { limit, offset }.validate()?;
    let documents = state.services.documents.clone();
    let running = state.running.start(&ctx);
    let _cancel_on_disconnect = CancelOnDrop(ctx.cancellation.clone());
    let page = run_blocking(move || {
        let _running = running;
        documents.find.run(&ctx, FindDocumentsArgs { query, options })
    })
    .await?;
    Ok(Json(page))
}

/// `GET /api/documents/damaged` → `{ items: [{ id, title, sourceFileName }] }`: the books that the list leaves out because their
/// bookkeeping can't be read. The names are `null` when no file says them any more.
pub async fn list_damaged(State(state): State<AppState>, Ctx(ctx): Ctx) -> Result<Json<DamagedBooksResponse>, ApiError> {
    let documents = state.services.documents.clone();
    let items = run_blocking(move || documents.list_damaged.run(&ctx, ())).await?;
    Ok(Json(DamagedBooksResponse { items }))
}

/// `GET /api/documents/{id}`. Cleaning an outdated document again can be cancelled as an import can.
pub async fn get_document(State(state): State<AppState>, Ctx(ctx): Ctx, Path(id): Path<String>) -> Result<Json<OpenedDocumentResponse>, ApiError> {
    let id = DocumentId::parse(&id)?;
    let documents = state.services.documents.clone();
    let running = state.running.start(&ctx);
    let _cancel_on_disconnect = CancelOnDrop(ctx.cancellation.clone());
    let opened = run_blocking(move || {
        let _running = running;
        documents.get_document.run(&ctx, GetDocumentArgs { id })
    })
    .await?;
    Ok(present_opened(opened))
}

/// `GET /api/documents/{id}/summary`, answered at once also while the document is being cleaned again.
pub async fn get_summary(State(state): State<AppState>, Ctx(ctx): Ctx, Path(id): Path<String>) -> Result<Json<OverviewResponse>, ApiError> {
    let id = DocumentId::parse(&id)?;
    let documents = state.services.documents.clone();
    let overview = run_blocking(move || documents.summary.run(&ctx, id)).await?;
    Ok(present_overview(overview))
}

/// `GET /api/documents/{id}/images/{imageId}`. The id is a hash of the file, so it can be cached for good.
pub async fn get_image(State(state): State<AppState>, Ctx(ctx): Ctx, Path((id, image_id)): Path<(String, String)>) -> Result<Response, ApiError> {
    let args = GetFigureImageArgs { document_id: DocumentId::parse(&id)?, image_id: ImageId::parse(&image_id)? };
    let mime_type = args.image_id.format().mime_type();
    let documents = state.services.documents.clone();
    let bytes = run_blocking(move || documents.figure_image.run(&ctx, args)).await?;
    let headers = [(header::CONTENT_TYPE, mime_type), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::CACHE_CONTROL, IMAGE_CACHE_CONTROL)];
    Ok((headers, bytes).into_response())
}

/// `DELETE /api/documents/{id}` → 204. The web page has no undo, so the book is removed and deleted at once; its
/// finished export files are kept.
pub async fn remove_document(State(state): State<AppState>, Ctx(ctx): Ctx, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    let id = DocumentId::parse(&id)?;
    let library = state.services.library.clone();
    run_blocking(move || {
        library.remove.run(&ctx, id)?;
        library.purge_removed.run(&ctx, PurgeRemovedDocumentsArgs::default())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/documents/{id}/position` with `{ sentenceId, listened? }`
pub async fn save_position(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    Path(id): Path<String>,
    ValidJson(body): ValidJson<PositionBody>,
) -> Result<StatusCode, ApiError> {
    let args = SaveReadingPositionArgs { id: DocumentId::parse(&id)?, sentence_id: SentenceId(body.sentence_id), listened: body.listened };
    let documents = state.services.documents.clone();
    run_blocking(move || documents.save_position.run(&ctx, args)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/documents/{id}/title` with `{ title: string | null }` → the summary with the name as it is kept.
pub async fn rename_document(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    Path(id): Path<String>,
    ValidJson(body): ValidJson<TitleBody>,
) -> Result<Json<DocumentSummary>, ApiError> {
    let args = RenameDocumentArgs { id: DocumentId::parse(&id)?, title: body.title };
    let library = state.services.library.clone();
    let summary = run_blocking(move || library.rename.run(&ctx, args)).await?;
    Ok(Json(summary))
}

// ---- upload reading ----

/// Every part counts toward `max_bytes`, so the request is cut off as soon as it is too large.
async fn read_upload(mut multipart: Multipart, max_bytes: usize) -> Result<UploadDto, ApiError> {
    let mut total = 0;
    let mut upload = None;
    while let Some(mut field) = multipart.next_field().await.map_err(multipart_error)? {
        let is_file = upload.is_none() && field.name() == Some(FILE_FIELD);
        let file_name = field.file_name().unwrap_or_default().to_string();
        let bytes = read_field(&mut field, &mut total, max_bytes).await?;
        if is_file {
            upload = Some(UploadDto { file_name, bytes });
        }
    }
    upload.ok_or_else(|| ApiError(AppError::new(ErrorName::UploadMissingFile).with_detail("no `file` part in the upload")))
}

async fn read_field(field: &mut Field<'_>, total: &mut usize, max_bytes: usize) -> Result<Vec<u8>, ApiError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = field.chunk().await.map_err(multipart_error)? {
        *total += chunk.len();
        if *total > max_bytes {
            return Err(ApiError(AppError::new(ErrorName::UploadTooLarge).with_detail(format!("upload exceeds {max_bytes} bytes"))));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn multipart_error(error: MultipartError) -> ApiError {
    let name = if error.status() == StatusCode::PAYLOAD_TOO_LARGE { ErrorName::UploadTooLarge } else { ErrorName::UploadMissingFile };
    ApiError(AppError::new(name).with_detail(error.body_text()))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};

    use crate::routes::{DAMAGED_DOCUMENTS_PATH, DOCUMENTS_PATH};
    use crate::test_support::{IMAGE_BYTES, NO_TEXT_PDF_BYTES, PDF_BYTES, TestApp, UPLOAD_MAX_BYTES, error_name, get, multipart, put_json, sentences, upload};

    const UNKNOWN_ID: &str = "00000000000000000000000000000000000000000000000000000000000000ff";

    fn document_path(id: &str) -> String {
        format!("{DOCUMENTS_PATH}/{id}")
    }

    fn position_path(id: &str) -> String {
        format!("{DOCUMENTS_PATH}/{id}/position")
    }

    fn assert_error(status: StatusCode, body: &Value, expected_status: StatusCode, expected_name: &str) {
        assert_eq!((status, error_name(body)), (expected_status, expected_name), "{body}");
        assert!(body["error"]["code"].is_number() && body["error"]["message"].is_string());
    }

    #[tokio::test]
    async fn a_new_pdf_is_created_and_the_same_pdf_again_is_already_in_library() {
        let app = TestApp::new();

        let (status, first) = app.json(upload("/home/me/Book.pdf", PDF_BYTES)).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(first["alreadyInLibrary"], false);
        let summary = &first["document"];
        assert_eq!((summary["title"].as_str(), summary["sourceFileName"].as_str()), (Some("Fake Book"), Some("Book.pdf")));
        assert_eq!((summary["pageCount"].as_u64(), summary["sentenceCount"].as_u64()), (Some(2), Some(u64::from(sentences::COUNT))));
        assert!(summary["lastSentenceId"].is_null() && summary["addedAt"].is_string() && summary["lastOpenedAt"].is_string());

        let (status, second) = app.json(upload("renamed.pdf", PDF_BYTES)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(second["alreadyInLibrary"], true);
        assert_eq!(second["document"]["id"], summary["id"]);
    }

    #[tokio::test]
    async fn upload_errors_have_the_registry_shape() {
        let app = TestApp::new();
        let too_large = vec![b'%'; UPLOAD_MAX_BYTES + 1];

        let (status, body) = app.json(upload("scan.pdf", NO_TEXT_PDF_BYTES)).await;
        assert_error(status, &body, StatusCode::UNPROCESSABLE_ENTITY, "PdfNoText");
        let (status, body) = app.json(upload("big.pdf", &too_large)).await;
        assert_error(status, &body, StatusCode::PAYLOAD_TOO_LARGE, "UploadTooLarge");
        let (status, body) = app.json(upload("notes.txt", b"plain text")).await;
        assert_error(status, &body, StatusCode::UNPROCESSABLE_ENTITY, "PdfInvalid");
        let (status, body) = app.json(multipart(&[("other", None, b"x")])).await;
        assert_error(status, &body, StatusCode::BAD_REQUEST, "UploadMissingFile");
    }

    #[tokio::test]
    async fn every_part_counts_toward_the_upload_limit() {
        let app = TestApp::new();
        let filler = vec![b'x'; UPLOAD_MAX_BYTES];

        let (status, body) = app.json(multipart(&[("note", None, &filler), ("file", Some("Book.pdf"), PDF_BYTES)])).await;

        assert_error(status, &body, StatusCode::PAYLOAD_TOO_LARGE, "UploadTooLarge");
    }

    #[tokio::test]
    async fn a_body_that_is_not_multipart_is_upload_missing_file() {
        let app = TestApp::new();
        let request = axum::http::Request::builder().method("POST").uri(DOCUMENTS_PATH).body(axum::body::Body::from("hello")).unwrap();

        let (status, body) = app.json(request).await;

        assert_error(status, &body, StatusCode::BAD_REQUEST, "UploadMissingFile");
    }

    #[tokio::test]
    async fn lists_recent_documents_with_paging() {
        let app = TestApp::new();
        let id = app.import_book().await;

        let (status, body) = app.json(get(&format!("{DOCUMENTS_PATH}?limit=20&offset=0"))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!((body["total"].as_u64(), body["limit"].as_u64(), body["offset"].as_u64()), (Some(1), Some(20), Some(0)));
        assert_eq!(body["items"][0]["id"], id.as_str());

        let (status, body) = app.json(get(&format!("{DOCUMENTS_PATH}?offset=1"))).await;
        assert_eq!((status, body["items"].as_array().map(Vec::len)), (StatusCode::OK, Some(0)));
    }

    #[tokio::test]
    async fn bad_paging_is_request_invalid() {
        let app = TestApp::new();

        for query in ["limit=0", "limit=101", "limit=abc", "offset=-1", "page=2"] {
            let (status, body) = app.json(get(&format!("{DOCUMENTS_PATH}?{query}"))).await;
            assert_error(status, &body, StatusCode::BAD_REQUEST, "RequestInvalid");
        }
    }

    #[tokio::test]
    async fn gets_the_document_with_its_reading_position() {
        let app = TestApp::new();
        let id = app.import_book().await;

        let (status, body) = app.json(get(&document_path(&id))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!((body["id"].as_str(), body["cleanerVersion"].as_u64()), (Some(id.as_str()), Some(1)));
        assert_eq!(body["blocks"][1]["sentences"][0]["text"], "Intro");
        assert_eq!(body["toc"], serde_json::json!([{ "id": 0, "title": "Intro", "level": 1, "sentenceId": 0, "pageIndex": 1 }]));
        assert_eq!(body["blocks"][4]["cue"]["id"], sentences::CODE_CUE);
        assert!(body["lastSentenceId"].is_null(), "{body}");

        let (status, _, _) = app.send(put_json(&position_path(&id), r#"{ "sentenceId": 3 }"#)).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, body) = app.json(get(&document_path(&id))).await;
        assert_eq!(body["lastSentenceId"], 3);
        let (_, list) = app.json(get(DOCUMENTS_PATH)).await;
        assert_eq!(list["items"][0]["lastSentenceId"], 3);
    }

    #[tokio::test]
    async fn a_place_carries_the_time_it_was_listened_to() {
        let app = TestApp::new();
        let id = app.import_book().await;
        let (_, body) = app.json(get(&document_path(&id))).await;
        assert!(body.as_object().unwrap().contains_key("listenedAt") && body["listenedAt"].is_null(), "{body}");

        assert_eq!(app.send(put_json(&position_path(&id), r#"{ "sentenceId": 3, "listened": true }"#)).await.0, StatusCode::NO_CONTENT);
        let (_, body) = app.json(get(&document_path(&id))).await;
        assert!(body["listenedAt"].is_string(), "{body}");
        let (_, list) = app.json(get(DOCUMENTS_PATH)).await;
        assert_eq!(list["items"][0]["listenedAt"], body["listenedAt"]);

        assert_eq!(app.send(put_json(&position_path(&id), r#"{ "sentenceId": 4 }"#)).await.0, StatusCode::NO_CONTENT);
        assert!(app.json(get(DOCUMENTS_PATH)).await.1["items"][0]["listenedAt"].is_null(), "an older page only says where");
    }

    #[tokio::test]
    async fn a_book_is_renamed_and_gets_its_own_title_back() {
        let app = TestApp::new();
        let id = app.import_book().await;
        let path = format!("{}/title", document_path(&id));

        let (status, body) = app.json(put_json(&path, r#"{ "title": "  Shore   Birds " }"#)).await;
        assert_eq!((status, body["title"].as_str(), body["pdfTitle"].as_str()), (StatusCode::OK, Some("Shore Birds"), Some("Fake Book")));
        assert_eq!(app.json(get(&document_path(&id))).await.1["title"], "Shore Birds");

        for bad in ["{}", r#"{ "title": " " }"#, r#"{ "title": 3 }"#, r#"{ "title": "X", "name": "X" }"#] {
            let (status, body) = app.json(put_json(&path, bad)).await;
            assert_error(status, &body, StatusCode::BAD_REQUEST, "RequestInvalid");
        }
        assert_eq!(app.json(get(DOCUMENTS_PATH)).await.1["items"][0]["title"], "Shore Birds");

        let (_, body) = app.json(put_json(&path, r#"{ "title": null }"#)).await;
        assert_eq!(body["title"], "Fake Book");
        let (status, body) = app.json(put_json(&format!("{}/title", document_path(UNKNOWN_ID)), r#"{ "title": "X" }"#)).await;
        assert_error(status, &body, StatusCode::NOT_FOUND, "DocumentNotFound");
    }

    #[tokio::test]
    async fn unknown_and_malformed_document_ids_are_document_not_found() {
        let app = TestApp::new();

        for id in [UNKNOWN_ID, "not-a-hash", "..%2F..%2Fetc"] {
            let (status, body) = app.json(get(&document_path(id))).await;
            assert_error(status, &body, StatusCode::NOT_FOUND, "DocumentNotFound");
            let (status, body) = app.json(put_json(&position_path(id), r#"{ "sentenceId": 0 }"#)).await;
            assert_error(status, &body, StatusCode::NOT_FOUND, "DocumentNotFound");
        }
    }

    #[tokio::test]
    async fn a_damaged_book_says_so_until_its_pdf_is_added_again() {
        let app = TestApp::new();
        let id = app.import_book().await;
        let text = app.data_dir.path().join("library").join(&id).join("document.json");
        let whole = std::fs::read(&text).unwrap();
        std::fs::write(&text, &whole[..whole.len() / 2]).unwrap();

        let (status, body) = app.json(get(&document_path(&id))).await;
        assert_error(status, &body, StatusCode::CONFLICT, "DocumentDamaged");

        assert_eq!(app.import_book().await, id);
        assert_eq!(app.json(get(&document_path(&id))).await.0, StatusCode::OK);
    }

    #[tokio::test]
    async fn a_book_that_the_list_leaves_out_is_named_among_the_damaged_ones() {
        let app = TestApp::new();
        let id = app.import_book().await;
        assert_eq!(app.json(get(DAMAGED_DOCUMENTS_PATH)).await, (StatusCode::OK, json!({ "items": [] })));
        let folder = app.data_dir.path().join("library").join(&id);
        let whole = std::fs::read(folder.join("meta.json")).unwrap();

        std::fs::write(folder.join("meta.json"), &whole[..whole.len() - 3]).unwrap();
        assert_eq!(app.json(get(DOCUMENTS_PATH)).await.1["total"], 0);
        let named = json!({ "items": [{ "id": id, "title": "Fake Book", "sourceFileName": "Book.pdf" }] });
        assert_eq!(app.json(get(DAMAGED_DOCUMENTS_PATH)).await.1, named);
        std::fs::write(folder.join("meta.json"), "").unwrap();
        assert_eq!(app.json(get(DAMAGED_DOCUMENTS_PATH)).await.1, named, "its text says it, too");
        std::fs::write(folder.join("document.json"), "").unwrap();
        assert_eq!(app.json(get(DAMAGED_DOCUMENTS_PATH)).await.1, json!({ "items": [{ "id": id, "title": null, "sourceFileName": null }] }));

        assert_eq!(app.import_book().await, id);
        assert_eq!(app.json(get(DAMAGED_DOCUMENTS_PATH)).await.1, json!({ "items": [] }));
        assert_eq!(app.json(get(DOCUMENTS_PATH)).await.1["total"], 1);
    }

    #[tokio::test]
    async fn position_errors() {
        let app = TestApp::new();
        let id = app.import_book().await;

        let (status, body) = app.json(put_json(&position_path(&id), &format!(r#"{{ "sentenceId": {} }}"#, sentences::COUNT))).await;
        assert_error(status, &body, StatusCode::NOT_FOUND, "SentenceNotFound");
        for bad in ["{}", r#"{ "sentenceId": -1 }"#, r#"{ "sentenceId": "3" }"#, "not json"] {
            let (status, body) = app.json(put_json(&position_path(&id), bad)).await;
            assert_error(status, &body, StatusCode::BAD_REQUEST, "RequestInvalid");
        }
    }

    fn delete(path: &str) -> axum::http::Request<axum::body::Body> {
        axum::http::Request::builder().method("DELETE").uri(path).body(axum::body::Body::empty()).unwrap()
    }

    #[tokio::test]
    async fn a_removed_document_is_gone_from_the_library_and_the_disk() {
        let app = TestApp::new();
        let id = app.import_book().await;
        assert_eq!(app.send(get(&format!("{}/sentences/1/audio?voice=af_heart", document_path(&id)))).await.0, StatusCode::OK);

        let (status, _, bytes) = app.send(delete(&document_path(&id))).await;

        assert_eq!((status, bytes.len()), (StatusCode::NO_CONTENT, 0));
        let (status, body) = app.json(get(&document_path(&id))).await;
        assert_error(status, &body, StatusCode::NOT_FOUND, "DocumentNotFound");
        assert_eq!(app.json(get(DOCUMENTS_PATH)).await.1["total"], 0);
        assert!(!app.data_dir.path().join("library").join(&id).exists());
        assert!(!app.data_dir.path().join("audio").join(&id).exists());
        let (status, body) = app.json(delete(&document_path(&id))).await;
        assert_error(status, &body, StatusCode::NOT_FOUND, "DocumentNotFound");
    }

    #[tokio::test]
    async fn summaries_carry_the_cleaner_version() {
        let app = TestApp::new();
        app.import_book().await;

        assert_eq!(app.json(get(DOCUMENTS_PATH)).await.1["items"][0]["cleanerVersion"], 1);
    }

    #[tokio::test]
    async fn one_summary_says_whether_opening_cleans_again() {
        let app = TestApp::new();
        let id = app.import_book().await;

        let (status, body) = app.json(get(&format!("{}/summary", document_path(&id)))).await;

        assert_eq!((status, body["id"].as_str(), body["isOutdated"].as_bool()), (StatusCode::OK, Some(id.as_str()), Some(false)));
        let (status, body) = app.json(get(&format!("{}/summary", document_path(UNKNOWN_ID)))).await;
        assert_error(status, &body, StatusCode::NOT_FOUND, "DocumentNotFound");
    }

    /// The fake book reads "Intro", "One." and "Two.", an address that nobody reads, and "Code example." instead of a line of code.
    #[tokio::test]
    async fn every_answer_with_a_book_says_what_is_left_of_it() {
        let app = TestApp::new();
        let (_, imported) = app.json(upload("book.pdf", PDF_BYTES)).await;
        let id = imported["document"]["id"].as_str().unwrap().to_string();
        let length =
            |chars, sentence, paragraph, title| json!({ "chars": chars, "sentenceBreaks": sentence, "paragraphBreaks": paragraph, "titleBreaks": title });
        let (nothing, cues, skipped) = (length(0, 0, 0, 0), length(13, 0, 0, 0), length(10, 0, 0, 0));
        let new = json!({ "isFinished": false, "left": { "text": length(13, 1, 1, 1), "cues": cues, "skipped": skipped, "footnotes": nothing } });
        assert_eq!(imported["document"]["reading"], new);

        app.send(put_json(&position_path(&id), r#"{ "sentenceId": 2, "listened": true }"#)).await;
        let begun = json!({ "isFinished": false, "left": { "text": length(4, 0, 1, 0), "cues": cues, "skipped": skipped, "footnotes": nothing } });
        let summary = app.json(get(&format!("{}/summary", document_path(&id)))).await.1;
        let list = app.json(get(DOCUMENTS_PATH)).await.1;
        assert_eq!((&summary["reading"], &list["items"][0]["reading"]), (&begun, &begun));

        app.send(put_json(&position_path(&id), r#"{ "sentenceId": 5, "listened": true }"#)).await;
        let finished = app.json(get(DOCUMENTS_PATH)).await.1["items"][0]["reading"].clone();
        assert_eq!((finished["isFinished"].as_bool(), &finished["left"]["text"], &finished["left"]["cues"]), (Some(true), &nothing, &cues));
    }

    #[tokio::test]
    async fn books_are_found_by_name_with_the_answer_of_the_list() {
        let app = TestApp::new();
        app.import_book().await;
        let find = |body: &str| {
            let mut request = put_json("/api/documents/find", body);
            *request.method_mut() = axum::http::Method::POST;
            request
        };

        let (status, found) = app.json(find(r#"{ "query": "fake b\u00f6ok" }"#)).await;
        assert_eq!((status, &found), (StatusCode::OK, &app.json(get(DOCUMENTS_PATH)).await.1));
        assert_eq!(app.json(find(r#"{ "query": "tides", "limit": 5, "offset": 0 }"#)).await.1, json!({ "items": [], "total": 0, "limit": 5, "offset": 0 }));
        assert_eq!(app.json(find(r#"{ "query": "" }"#)).await.1["total"], 1);
        for wrong in ["{}", r#"{ "query": 1 }"#, r#"{ "query": "a", "limit": 0 }"#, r#"{ "query": "a", "limit": 101 }"#, r#"{ "query": "a", "offset": -1 }"#] {
            let (status, body) = app.json(find(wrong)).await;
            assert_error(status, &body, StatusCode::BAD_REQUEST, "RequestInvalid");
        }
        assert_eq!(app.send(get("/api/documents/find")).await.0, StatusCode::METHOD_NOT_ALLOWED);
    }

    #[tokio::test]
    async fn a_figure_is_served_as_its_file_and_goes_with_its_book() {
        let app = TestApp::new();
        let (_, imported) = app.json(upload("book.pdf", PDF_BYTES)).await;
        let id = imported["document"]["id"].as_str().unwrap().to_string();
        let (_, document) = app.json(get(&document_path(&id))).await;
        let figure = &document["blocks"][0];
        assert_eq!((figure["kind"].as_str(), figure["spoken"].as_bool(), figure["sentences"].as_array().map(Vec::len)), (Some("figure"), Some(false), Some(0)));
        assert_eq!((figure["image"]["width"].as_u64(), figure["image"]["columnShare"].as_f64()), (Some(30), Some(0.5)));
        let path = format!("{}/images/{}", document_path(&id), figure["image"]["id"].as_str().unwrap());

        let (status, headers, body) = app.send(get(&path)).await;
        assert_eq!((status, body.as_ref()), (StatusCode::OK, IMAGE_BYTES));
        assert_eq!(headers["content-type"], "image/png");
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert!(headers["cache-control"].to_str().unwrap().contains("immutable"));

        for unknown in [format!("{}/images/{}.png", document_path(&id), "0".repeat(32)), format!("{}/images/meta.json", document_path(&id))] {
            let (status, body) = app.json(get(&unknown)).await;
            assert_eq!((status, error_name(&body)), (StatusCode::NOT_FOUND, "ImageNotFound"), "{unknown}");
        }
    }
}
