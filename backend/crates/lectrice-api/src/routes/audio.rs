use axum::extract::{Path, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use lectrice_app::UseCase;
use lectrice_app::speech::{SpeakSentenceArgs, SpokenSentence};
use lectrice_domain::{DocumentId, PauseStyle, ReadAloud, VoiceId};
use serde::Deserialize;

use super::extract::{CancelOnDrop, ValidQuery, invalid, run_blocking, sentence_id};
use crate::context::Ctx;
use crate::error::ApiError;
use crate::state::AppState;

/// The player's speed range (spec §4).
const MIN_RATE: f32 = 0.75;
const MAX_RATE: f32 = 2.0;
const DEFAULT_RATE: f32 = 1.0;
/// Longer than any player takes; more would only hide a mistake.
const MAX_CLIP_GAP_MS: u32 = 1_000;
/// So much of the clip's end is the pause, in ms at 1x. The page reads it, so CORS has to name it.
pub const PAUSE_MS_HEADER: HeaderName = HeaderName::from_static("x-pause-ms");

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AudioQuery {
    voice: String,
    rate: Option<f32>,
    read_skipped: Option<bool>,
    read_footnotes: Option<bool>,
    /// Missing in what an older page asks: it hears what it always heard.
    #[serde(default)]
    pauses: PauseStyle,
    /// How long changing to the next clip takes in the player, in ms.
    #[serde(default)]
    gap: u32,
}

struct ValidAudioQuery {
    voice_id: VoiceId,
    rate: f32,
    read_aloud: ReadAloud,
    pauses: PauseStyle,
    clip_gap_ms: u32,
}

impl AudioQuery {
    fn validate(self) -> Result<ValidAudioQuery, ApiError> {
        let voice = self.voice.trim();
        if voice.is_empty() {
            return Err(invalid("voice must not be empty"));
        }
        let rate = self.rate.unwrap_or(DEFAULT_RATE);
        if !(MIN_RATE..=MAX_RATE).contains(&rate) {
            return Err(invalid(format!("rate must be between {MIN_RATE} and {MAX_RATE}")));
        }
        if self.gap > MAX_CLIP_GAP_MS {
            return Err(invalid(format!("gap must be at most {MAX_CLIP_GAP_MS} ms")));
        }
        let read_aloud = ReadAloud { skipped_blocks: self.read_skipped.unwrap_or(false), footnotes: self.read_footnotes.unwrap_or(false) };
        Ok(ValidAudioQuery { voice_id: VoiceId::new(voice), rate, read_aloud, pauses: self.pauses, clip_gap_ms: self.gap })
    }
}

fn present(spoken: SpokenSentence) -> Response {
    let pause = (PAUSE_MS_HEADER, HeaderValue::from(spoken.pause_ms));
    ([pause], [(CONTENT_TYPE, spoken.mime_type)], spoken.bytes).into_response()
}

/// `GET /api/documents/{id}/sentences/{sentenceId}/audio?voice=af_heart&rate=1.5&readSkipped=false&readFootnotes=false&pauses=natural&gap=80`.
/// The pause before the next sentence is the end of the clip, `x-pause-ms` long at 1x. Cancelled as an import is, by a listener who has
/// jumped on: a sentence that waits its turn then leaves the queue.
pub async fn get_sentence_audio(
    State(state): State<AppState>,
    Ctx(ctx): Ctx,
    Path((id, sentence)): Path<(String, String)>,
    ValidQuery(query): ValidQuery<AudioQuery>,
) -> Result<Response, ApiError> {
    let query = query.validate()?;
    let args = SpeakSentenceArgs {
        document_id: DocumentId::parse(&id)?,
        sentence_id: sentence_id(&sentence)?,
        voice_id: query.voice_id,
        rate: query.rate,
        read_aloud: query.read_aloud,
        plan_ahead: true,
        pauses: query.pauses,
        clip_gap_ms: query.clip_gap_ms,
    };
    let speech = state.services.speech()?;
    let running = state.running.start(&ctx);
    let _cancel_on_disconnect = CancelOnDrop(ctx.cancellation.clone());
    let spoken = run_blocking(move || {
        let _running = running;
        speech.speak_sentence.run(&ctx, args)
    })
    .await?;
    Ok(present(spoken))
}

/// `DELETE /api/documents/{id}/read-ahead` → 204, also when there is none. For a reader that leaves the book: exports needn't wait for sentences
/// that nobody is about to hear. The next sentence asked for starts it again.
pub async fn stop_read_ahead(State(state): State<AppState>, Ctx(ctx): Ctx, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    let id = DocumentId::parse(&id)?;
    let speech = state.services.speech()?;
    run_blocking(move || speech.stop_read_ahead.run(&ctx, id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    use axum::body::Body;
    use axum::http::header::{ACCESS_CONTROL_EXPOSE_HEADERS, CONTENT_TYPE};
    use axum::http::{HeaderValue, Request, StatusCode};

    use crate::composition::build_speech_engine;
    use crate::config::{SpeechConfig, SpeechEngineKind};
    use crate::context::REQUEST_ID_HEADER;
    use crate::routes::DOCUMENTS_PATH;
    use crate::test_support::{HeldEngine, SPEC_READ_AHEAD, TestApp, error_name, get, sentences};

    const WAV_HEADER_BYTES: usize = 44;
    const CANCELLED: u16 = 499;
    const KOKORO_MODEL_DIR: &str = "../../../models/kokoro-multi-lang-v1_0";

    fn audio_path(id: &str, sentence: impl std::fmt::Display, query: &str) -> String {
        format!("{DOCUMENTS_PATH}/{id}/sentences/{sentence}/audio?{query}")
    }

    fn is_wav(bytes: &[u8]) -> bool {
        bytes.len() > WAV_HEADER_BYTES && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
    }

    #[tokio::test]
    async fn returns_wav_and_caches_it() {
        let app = TestApp::new();
        let id = app.import_book().await;
        let path = audio_path(&id, sentences::FIRST, "voice=af_heart&rate=1.5&readSkipped=false");

        let (status, headers, first) = app.send(get(&path)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[CONTENT_TYPE], "audio/wav");
        assert!(is_wav(&first));

        let (_, _, second) = app.send(get(&path)).await;
        assert_eq!(first, second);
        assert_eq!(app.engine.calls(), 1);
        let cached = app.data_dir.path().join("audio").join(&id).join("c1/fake-engine/af_heart/1.wav");
        assert!(cached.is_file());
    }

    fn seconds(wav: &[u8]) -> f64 {
        (wav.len() - WAV_HEADER_BYTES) as f64 / 2.0 / 24_000.0
    }

    /// The fake book reads: a heading, "One." and "Two." in a paragraph, a silent one, the cue of a code block.
    #[tokio::test]
    async fn the_clip_ends_with_the_pause_of_the_setting_and_says_how_long_it_is() {
        let app = TestApp::new();
        let id = app.import_book().await;
        let ask = async |sentence: u32, query: &str| {
            let request = get(&audio_path(&id, sentence, &format!("voice=af_heart{query}")));
            let (status, headers, bytes) = app.send(request).await;
            assert_eq!((status, headers[ACCESS_CONTROL_EXPOSE_HEADERS].to_str().unwrap()), (StatusCode::OK, "x-pause-ms"));
            (headers["x-pause-ms"].to_str().unwrap().to_string(), seconds(&bytes))
        };

        let cases = [
            (sentences::HEADING, "&pauses=natural", "700"),
            (sentences::FIRST, "&pauses=natural", "250"),
            (sentences::SECOND, "&pauses=natural", "550"),
            (sentences::ONLY_URL, "&pauses=natural", "0"),
            (sentences::CODE_CUE, "&pauses=natural", "0"),
            (sentences::FIRST, "&pauses=long", "500"),
            (sentences::FIRST, "&pauses=short", "0"),
            (sentences::FIRST, "", "0"),
            (sentences::FIRST, "&pauses=long&gap=240", "260"),
            (sentences::FIRST, "&pauses=long&gap=240&rate=2", "20"),
            (sentences::FIRST, "&pauses=long&gap=600", "0"),
        ];
        for (sentence, query, expected) in cases {
            let (pause, length) = ask(sentence, query).await;
            let without = ask(sentence, "").await.1;
            assert_eq!(pause, expected, "{sentence}{query}");
            assert!((length - without - expected.parse::<f64>().unwrap() / 1_000.0).abs() < 1e-3, "{sentence}{query}");
        }
        assert_eq!(app.engine.calls(), 4, "another setting costs no new speech");
        let cached = std::fs::read(app.data_dir.path().join("audio").join(&id).join("c1/fake-engine/af_heart/1.wav")).unwrap();
        assert_eq!(seconds(&cached), ask(sentences::FIRST, "").await.1, "and the cache holds no pause");
    }

    #[tokio::test]
    async fn a_request_fills_the_read_ahead_in_playback_order() {
        let app = TestApp::with_read_ahead(SPEC_READ_AHEAD);
        let id = app.import_book().await;

        let (status, _, _) = app.send(get(&audio_path(&id, sentences::FIRST, "voice=af_heart"))).await;

        assert_eq!(status, StatusCode::OK);
        let voice_dir = app.data_dir.path().join("audio").join(&id).join("c1/fake-engine/af_heart");
        let started = std::time::Instant::now();
        // The URL-only sentence is silent and the code text is skipped; the code cue is read ahead.
        let expected = ["1.wav", "2.wav", "5.wav"];
        while !expected.iter().all(|name| voice_dir.join(name).is_file()) {
            assert!(started.elapsed() < std::time::Duration::from_secs(5), "read-ahead never filled the cache");
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(app.engine.calls(), 3);
        assert!(!voice_dir.join("3.wav").exists() && !voice_dir.join("4.wav").exists());
    }

    #[tokio::test]
    async fn leaving_a_book_stops_its_read_ahead_whether_there_is_one_or_not() {
        let app = TestApp::with_read_ahead(SPEC_READ_AHEAD);
        let id = app.import_book().await;
        let stop = |id: &str| Request::builder().method("DELETE").uri(format!("{DOCUMENTS_PATH}/{id}/read-ahead")).body(Body::empty()).unwrap();
        app.send(get(&audio_path(&id, sentences::FIRST, "voice=af_heart"))).await;

        for _ in 0..2 {
            assert_eq!(app.send(stop(&id)).await.0, StatusCode::NO_CONTENT);
        }
        assert_eq!(app.send(stop("nope")).await.0, StatusCode::NOT_FOUND);
    }

    fn ask(id: &str, sentence: u32, request_id: &'static str) -> Request<Body> {
        let mut request = get(&audio_path(id, sentence, "voice=af_heart"));
        request.headers_mut().insert(REQUEST_ID_HEADER, HeaderValue::from_static(request_id));
        request
    }

    /// Answers once the request has ended, so by then the sentence is out of the queue.
    async fn cancel(app: &TestApp, request_id: &str) -> StatusCode {
        // The request it is for has to come first, though a cancel that overtakes it counts, too.
        tokio::time::sleep(Duration::from_millis(50)).await;
        app.send(Request::builder().method("DELETE").uri(format!("/api/requests/{request_id}")).body(Body::empty()).unwrap()).await.0
    }

    /// The desktop's bridge has no connection to drop: a page that jumps on says so by the id of the request.
    #[tokio::test]
    async fn a_sentence_that_waits_its_turn_is_withdrawn_by_its_request_id() {
        let engine = Arc::new(HeldEngine::default());
        let app = TestApp::with_engine(engine.clone());
        let id = app.import_book().await;

        // The second is asked for when the first is being made, so that it is the one that waits.
        let (first, given_up) = tokio::join!(app.send(ask(&id, sentences::FIRST, "first")), async {
            engine.wait_until_held().await;
            let (given_up, ()) = tokio::join!(app.json(ask(&id, sentences::SECOND, "second")), async {
                assert_eq!(cancel(&app, "second").await, StatusCode::NO_CONTENT);
                engine.release();
            });
            given_up
        });

        assert_eq!((given_up.0.as_u16(), error_name(&given_up.1)), (CANCELLED, "RequestCancelled"));
        assert_eq!(first.0, StatusCode::OK);
        assert_eq!(engine.spoken(), ["One."], "nobody waits for the second sentence");
        assert_eq!(app.send(ask(&id, sentences::SECOND, "third")).await.0, StatusCode::OK, "asked for again");
    }

    #[tokio::test]
    async fn giving_up_a_sentence_takes_it_from_nobody_else_who_waits_for_it() {
        let engine = Arc::new(HeldEngine::default());
        let app = TestApp::with_engine(engine.clone());
        let id = app.import_book().await;

        let (first, (given_up, other, ())) = tokio::join!(app.send(ask(&id, sentences::FIRST, "first")), async {
            engine.wait_until_held().await;
            tokio::join!(app.json(ask(&id, sentences::SECOND, "given-up")), app.send(ask(&id, sentences::SECOND, "other")), async {
                cancel(&app, "given-up").await;
                engine.release();
            })
        });

        assert_eq!((first.0, given_up.0.as_u16(), other.0), (StatusCode::OK, CANCELLED, StatusCode::OK));
        assert!(is_wav(&other.2));
        assert_eq!(engine.spoken(), ["One.", "Two."]);
    }

    /// A cancel can overtake its request. Such a request must not move the read-ahead and the cache window back to a place that was left.
    #[tokio::test]
    async fn a_sentence_given_up_before_it_was_asked_for_changes_nothing() {
        let app = TestApp::with_read_ahead(SPEC_READ_AHEAD);
        let id = app.import_book().await;
        cancel(&app, "early").await;

        let (status, body) = app.json(ask(&id, sentences::FIRST, "early")).await;

        assert_eq!((status.as_u16(), error_name(&body)), (CANCELLED, "RequestCancelled"));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(app.engine.calls(), 0);
    }

    #[tokio::test]
    async fn rate_and_read_skipped_are_optional_and_cues_are_spoken() {
        let app = TestApp::new();
        let id = app.import_book().await;

        let (status, _, bytes) = app.send(get(&audio_path(&id, sentences::CODE_CUE, "voice=af_heart"))).await;

        assert_eq!(status, StatusCode::OK);
        assert!(is_wav(&bytes));
        assert_eq!(app.engine.calls(), 1);
    }

    #[tokio::test]
    async fn empty_speech_text_is_short_silence_without_the_engine() {
        let app = TestApp::new();
        let id = app.import_book().await;

        let (status, _, bytes) = app.send(get(&audio_path(&id, sentences::ONLY_URL, "voice=af_heart"))).await;

        assert_eq!(status, StatusCode::OK);
        assert!(is_wav(&bytes));
        assert!(bytes[WAV_HEADER_BYTES..].iter().all(|byte| *byte == 0));
        assert_eq!(app.engine.calls(), 0);
    }

    #[tokio::test]
    async fn unknown_voice_sentence_and_document() {
        let app = TestApp::new();
        let id = app.import_book().await;
        let unknown_document = "00000000000000000000000000000000000000000000000000000000000000ff";
        let cases = [
            (audio_path(&id, sentences::FIRST, "voice=zz_nobody"), StatusCode::BAD_REQUEST, "VoiceUnknown"),
            (audio_path(&id, sentences::COUNT, "voice=af_heart"), StatusCode::NOT_FOUND, "SentenceNotFound"),
            (audio_path(&id, "abc", "voice=af_heart"), StatusCode::NOT_FOUND, "SentenceNotFound"),
            (audio_path(unknown_document, sentences::FIRST, "voice=af_heart"), StatusCode::NOT_FOUND, "DocumentNotFound"),
            (audio_path("nope", sentences::FIRST, "voice=af_heart"), StatusCode::NOT_FOUND, "DocumentNotFound"),
        ];

        for (path, expected_status, expected_name) in cases {
            let (status, body) = app.json(get(&path)).await;
            assert_eq!((status, error_name(&body)), (expected_status, expected_name), "{path}");
        }
        assert_eq!(app.engine.calls(), 0);
    }

    #[tokio::test]
    async fn bad_query_params_are_request_invalid() {
        let app = TestApp::new();
        let id = app.import_book().await;
        let queries = [
            "",
            "voice=",
            "voice=af_heart&rate=0.5",
            "voice=af_heart&rate=2.5",
            "voice=af_heart&rate=NaN",
            "voice=af_heart&rate=fast",
            "voice=af_heart&readSkipped=maybe",
            "voice=af_heart&speed=1",
            "voice=af_heart&pauses=huge",
            "voice=af_heart&pauses=",
            "voice=af_heart&gap=1001",
            "voice=af_heart&gap=-1",
            "voice=af_heart&gap=0.5",
        ];

        for query in queries {
            let (status, body) = app.json(get(&audio_path(&id, sentences::FIRST, query))).await;
            assert_eq!((status, error_name(&body)), (StatusCode::BAD_REQUEST, "RequestInvalid"), "{query}");
        }
    }

    #[tokio::test]
    async fn a_failed_engine_is_speech_engine_unavailable() {
        let app = TestApp::without_engine();
        let id = app.import_book().await;

        let (status, body) = app.json(get(&audio_path(&id, sentences::HEADING, "voice=af_heart"))).await;

        assert_eq!((status, error_name(&body)), (StatusCode::SERVICE_UNAVAILABLE, "SpeechEngineUnavailable"));
    }

    /// Needs the Kokoro bundle in `models/`: `cargo test -p lectrice-api -- --ignored`.
    #[tokio::test]
    #[ignore = "loads the real Kokoro model"]
    async fn the_real_engine_speaks_a_sentence() {
        let model_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(KOKORO_MODEL_DIR);
        let config = SpeechConfig { engine: SpeechEngineKind::Kokoro, model_dir, default_voice: "af_heart".into(), num_threads: 4, provider: "cpu".into() };
        let engine = build_speech_engine(&config).unwrap();
        let app = TestApp::with_engine(engine);
        let id = app.import_book().await;

        let (status, headers, bytes) = app.send(get(&audio_path(&id, sentences::FIRST, "voice=af_heart"))).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[CONTENT_TYPE], "audio/wav");
        assert!(is_wav(&bytes));
        assert!(bytes.len() > WAV_HEADER_BYTES + 24_000, "expected well over half a second of 16-bit audio");
    }
}
