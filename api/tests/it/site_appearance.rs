//! Внешний вид сайта: выбор администратора (праздник, сезон, эффекты), чтение сайтом, аудит. Нужны DATABASE_URL и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{TOK_ADMIN, TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const U: i64 = 9701;

async fn put_admin(app: &TestApp, body: Value) -> common::Resp {
    app.call(
        Method::PUT,
        "/v1/admin/site/appearance",
        Some(TOK_ADMIN),
        None,
        Some(body),
    )
    .await
}

#[sqlx::test]
async fn the_site_starts_with_the_calendar_holiday_the_date_season_and_effects_on(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app.get("/v1/site/appearance", TOK_DIARY, U).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["holiday"], "auto");
    assert_eq!(r.body["season"], "auto");
    assert_eq!(r.body["fx"], true);
}

#[sqlx::test]
async fn the_admin_replaces_the_choice_the_site_sees_it_and_the_change_is_audited(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = put_admin(
        &app,
        json!({"holiday": "newyear", "season": "winter", "fx": false}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["holiday"], "newyear");
    let seen = app.get("/v1/site/appearance", TOK_DIARY, U).await.body;
    assert_eq!(
        (
            seen["holiday"].clone(),
            seen["season"].clone(),
            seen["fx"].clone()
        ),
        (json!("newyear"), json!("winter"), json!(false))
    );
    let admin_view = app
        .call(
            Method::GET,
            "/v1/admin/site/appearance",
            Some(TOK_ADMIN),
            None,
            None,
        )
        .await;
    assert_eq!(admin_view.body["holiday"], "newyear");
    let (action, before, after): (String, Value, Value) =
        sqlx::query_as("select action, before_data, after_data from hub.audit_log where action = 'site.appearance.put'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(action, "site.appearance.put");
    assert_eq!(
        before,
        json!({"holiday": "auto", "season": "auto", "fx": true})
    );
    assert_eq!(
        after,
        json!({"holiday": "newyear", "season": "winter", "fx": false})
    );
    // повтор той же операции безопасен
    assert_eq!(
        put_admin(
            &app,
            json!({"holiday": "newyear", "season": "winter", "fx": false})
        )
        .await
        .status,
        StatusCode::OK
    );
}

#[sqlx::test]
async fn only_known_holidays_and_seasons_are_accepted_and_the_body_is_whole(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for body in [
        json!({"holiday": "easter", "season": "auto", "fx": true}),
        json!({"holiday": "auto", "season": "monsoon", "fx": true}),
        json!({"holiday": "auto", "season": "auto"}),
        json!({"holiday": "auto", "season": "auto", "fx": true, "extra": 1}),
    ] {
        assert_eq!(
            put_admin(&app, body.clone()).await.status,
            StatusCode::BAD_REQUEST,
            "{body}"
        );
    }
    for holiday in [
        "auto",
        "off",
        "newyear",
        "defender",
        "women",
        "victory",
        "halloween",
    ] {
        assert_eq!(
            put_admin(
                &app,
                json!({"holiday": holiday, "season": "auto", "fx": true})
            )
            .await
            .status,
            StatusCode::OK,
            "{holiday}"
        );
    }
    assert_eq!(
        app.get("/v1/site/appearance", TOK_DIARY, U).await.body["holiday"],
        "halloween"
    );
}

#[sqlx::test]
async fn a_bot_token_cannot_change_the_look_and_an_admin_token_is_not_a_user(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app
        .call(
            Method::PUT,
            "/v1/admin/site/appearance",
            Some(TOK_DIARY),
            Some(U),
            Some(json!({"holiday": "off", "season": "auto", "fx": true})),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let none = app
        .call(
            Method::PUT,
            "/v1/admin/site/appearance",
            None,
            None,
            Some(json!({"holiday": "off", "season": "auto", "fx": true})),
        )
        .await;
    assert_eq!(none.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        app.get("/v1/site/appearance", TOK_DIARY, U).await.body["holiday"],
        "auto"
    );
}
