use axum::Json;
use axum::extract::{Path, State};
use lectrice_app::UseCase;
use lectrice_app::corrections::SwitchCorrectionArgs;
use lectrice_domain::CorrectionEntry;
use serde::{Deserialize, Serialize};

use super::extract::{ValidJson, run_blocking};
use crate::context::Ctx;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct CorrectionList {
    items: Vec<CorrectionEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwitchBody {
    on: bool,
}

/// `GET /api/corrections`: "Words from Lectrice", the list of corrections of what is spoken, in the order to show.
pub async fn list_corrections(State(state): State<AppState>, Ctx(ctx): Ctx) -> Result<Json<CorrectionList>, ApiError> {
    let corrections = state.services.corrections.clone();
    let items = run_blocking(move || corrections.list.run(&ctx, ())).await?;
    Ok(Json(CorrectionList { items }))
}

/// `PUT /api/corrections/{id}` with `{ on: boolean }`: switches one entry for every book and answers with it.
pub async fn switch_correction(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    Path(id): Path<String>,
    ValidJson(SwitchBody { on }): ValidJson<SwitchBody>,
) -> Result<Json<CorrectionEntry>, ApiError> {
    let corrections = state.services.corrections.clone();
    Ok(Json(run_blocking(move || corrections.switch.run(&ctx, SwitchCorrectionArgs { id, on })).await?))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;

    use crate::routes::CORRECTIONS_PATH;
    use crate::test_support::{TestApp, error_name, get, put_json};

    #[tokio::test]
    async fn the_list_shows_what_each_entry_does_also_without_a_voice() {
        let (status, list) = TestApp::without_engine().json(get(CORRECTIONS_PATH)).await;
        assert_eq!(status, StatusCode::OK);
        let entry = |id: &str| list["items"].as_array().unwrap().iter().find(|entry| entry["id"] == id).unwrap().clone();
        let expected = json!({
            "id": "rulers",
            "kind": "rule",
            "name": "Kings, queens and popes",
            "explanation": "The Roman numeral after a ruler’s name is read as “the Eighth”.",
            "examples": [{ "written": "Henry VIII", "spoken": "Henry the Eighth" }, { "written": "Elizabeth II", "spoken": "Elizabeth the Second" }],
            "on": true
        });
        assert_eq!(entry("rulers"), expected);
        assert_eq!(entry("approximately")["kind"], "word");
    }

    #[tokio::test]
    async fn an_entry_is_switched_off_and_on_again() {
        let app = TestApp::new();
        let path = format!("{CORRECTIONS_PATH}/money");
        for on in [false, true] {
            let (status, entry) = app.json(put_json(&path, &json!({ "on": on }).to_string())).await;
            assert_eq!((status, &entry["id"], &entry["on"]), (StatusCode::OK, &json!("money"), &json!(on)));
            let (_, list) = app.json(get(CORRECTIONS_PATH)).await;
            assert!(list["items"].as_array().unwrap().contains(&entry));
        }
    }

    #[tokio::test]
    async fn wrong_switches_get_registry_errors() {
        let app = TestApp::new();
        for (id, body, status, name) in [
            ("of-tomorrow", r#"{ "on": false }"#, StatusCode::NOT_FOUND, "CorrectionNotFound"),
            ("money", "{}", StatusCode::BAD_REQUEST, "RequestInvalid"),
            ("money", r#"{ "on": "no" }"#, StatusCode::BAD_REQUEST, "RequestInvalid"),
            ("money", r#"{ "on": true, "spoken": "x" }"#, StatusCode::BAD_REQUEST, "RequestInvalid"),
        ] {
            let (answered, error) = app.json(put_json(&format!("{CORRECTIONS_PATH}/{id}"), body)).await;
            assert_eq!((answered, error_name(&error)), (status, name), "{id} {body}");
        }
    }
}
