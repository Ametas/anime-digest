//! ASR не получает пользовательских данных кроме языка и самих отсчётов.
use crate::common::{
    TOK_ADMIN, TOK_DIARY, TestApp,
    mock::{Mock, Reply},
};
use anime_api::services::speech::SpeechClient;
use axum::http::{Method, StatusCode};
use serde_json::json;
use sqlx::PgPool;

const USER: i64 = 17171;
const PATH: &str = "/v1/me/speech";
const RU: &str = "/v1/me/speech?lang=ru";

#[test]
fn restricts_audio_destination_to_internal_service_or_loopback() {
    assert!(SpeechClient::new(None).is_ok());
    assert!(SpeechClient::new(Some("http://[::1]:8080/".into())).is_ok());
    for url in [
        "http://asr.example.org",
        "http://asr@outside.example.org",
        "http://user:password@asr",
        "http://asr/other",
        "http://asr?other=1",
        "http://asr#fragment",
        "file:///tmp/voice",
    ] {
        assert!(SpeechClient::new(Some(url.into())).is_err());
    }
}

async fn switch(app: &TestApp, enabled: bool) {
    switch_feature(app, "speech_server", enabled).await;
}

async fn switch_feature(app: &TestApp, key: &str, enabled: bool) {
    let resp = app
        .call(
            Method::PUT,
            &format!("/v1/admin/features/{key}"),
            Some(TOK_ADMIN),
            None,
            Some(json!({"enabled":enabled})),
        )
        .await;
    assert_eq!(resp.status, StatusCode::OK);
}

#[sqlx::test]
async fn requires_user_and_switch_and_only_forwards_pcm(pool: PgPool) {
    let mock = Mock::start().await;
    mock.on("GET /ready", vec![Reply::json("ok")]);
    mock.on(
        "POST /transcribe",
        vec![Reply::json(r#"{"text":"Привет!","private":true}"#)],
    );
    let app = TestApp::with_vars(pool, &[("ASR_BASE_URL", &mock.url)]).await;
    assert_eq!(app.get(PATH, TOK_DIARY, USER).await.status, 404);
    assert_eq!(
        app.post_raw(RU, TOK_DIARY, USER, vec![0; 4]).await.status,
        404
    );
    switch(&app, true).await;
    assert_eq!(
        app.call(Method::GET, PATH, None, None, None).await.status,
        401
    );
    assert!(mock.seen().is_empty());
    let info = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(info.status, 200);
    assert_eq!(
        info.body,
        json!({"languages":["ru","en","uk"],"max_seconds":30,"sample_rate_hz":16000,"requests_per_minute":10})
    );
    let r = app.post_raw(RU, TOK_DIARY, USER, b"abcd".to_vec()).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.headers["cache-control"], "no-store");
    assert_eq!(r.body, json!({"text":"Привет!"}));
    let seen = mock.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[1].query, "lang=ru");
    assert_eq!(seen[1].body, "abcd");
    for call in &seen {
        assert!(!call.headers.iter().any(|(key, _)| matches!(
            key.as_str(),
            "cookie" | "x-service-token" | "x-on-behalf-of" | "authorization"
        )));
    }
    switch(&app, false).await;
    assert_eq!(app.get(PATH, TOK_DIARY, USER).await.status, 404);
}

#[sqlx::test]
async fn rejects_bad_audio_and_limits_by_user(pool: PgPool) {
    let mock = Mock::start().await;
    mock.on("POST /transcribe", vec![Reply::json(r#"{"text":""}"#)]);
    let app = TestApp::with_vars(pool, &[("ASR_BASE_URL", &mock.url)]).await;
    switch(&app, true).await;
    for (url, n, code) in [
        (PATH, 2, 400),
        ("/v1/me/speech?lang=xx", 2, 400),
        (RU, 0, 400),
        (RU, 1, 400),
        (RU, 960002, 413),
    ] {
        assert_eq!(
            app.post_raw(url, TOK_DIARY, USER, vec![0; n]).await.status,
            code
        );
    }
    assert_eq!(app.post(RU, TOK_DIARY, USER, json!({})).await.status, 400);
    assert_eq!(mock.count("POST /transcribe"), 0);
    // У лимитера общее фиксированное окно. Не начинаем серию на границе двух минут.
    let remaining = 60 - chrono::Utc::now().timestamp().rem_euclid(60);
    if remaining <= 3 {
        tokio::time::sleep(std::time::Duration::from_secs(remaining as u64)).await;
    }
    for _ in 0..10 {
        assert_eq!(
            app.post_raw(RU, TOK_DIARY, USER, vec![0; 2]).await.status,
            200
        );
    }
    assert_eq!(
        app.post_raw(RU, TOK_DIARY, USER, vec![0; 2]).await.status,
        429
    );
    assert_eq!(
        app.post_raw(RU, TOK_DIARY, USER + 1, vec![0; 960000])
            .await
            .status,
        200
    );
    assert_eq!(mock.count("POST /transcribe"), 11);
}

#[sqlx::test]
async fn hides_internal_errors_and_propagates_capacity(pool: PgPool) {
    let mock = Mock::start().await;
    mock.on(
        "POST /transcribe",
        vec![
            Reply::status(429),
            Reply::status(500),
            Reply::json("private"),
            Reply::status(302),
        ],
    );
    let app = TestApp::with_vars(pool, &[("ASR_BASE_URL", &mock.url)]).await;
    switch(&app, true).await;
    assert_eq!(app.get(PATH, TOK_DIARY, USER).await.status, 503);
    for code in [429, 503, 503, 503] {
        let r = app.post_raw(RU, TOK_DIARY, USER, vec![0; 2]).await;
        assert_eq!(r.status, code);
        assert!(!r.body.to_string().contains("private"));
    }
    assert_eq!(mock.count("POST /transcribe"), 4);
}

#[sqlx::test]
async fn on_device_recognition_is_off_until_the_admin_allows_it(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let allowed =
        async || app.get("/v1/me", TOK_DIARY, USER).await.body["features"]["speech_device"].clone();
    assert_eq!(allowed().await, json!(false));
    switch_feature(&app, "speech_device", true).await;
    assert_eq!(allowed().await, json!(true));
    // Разрешение для устройства не включает сервер.
    assert_eq!(app.get(PATH, TOK_DIARY, USER).await.status, 404);
    switch_feature(&app, "speech_device", false).await;
    assert_eq!(allowed().await, json!(false));
}
