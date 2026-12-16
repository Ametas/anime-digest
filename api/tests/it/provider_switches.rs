//! Переключатели источников из админки: сильнее `.env`, но не сильнее политики и учётных данных; общий для API и воркера через БД.
//! Запуск: `make test-db` (нужны Postgres и Redis).

use crate::common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn put(app: &TestApp, code: &str, body: Value) -> Resp {
    app.call_with(
        Method::PUT,
        &format!("/v1/admin/catalog/providers/{code}"),
        Some(TOK_ADMIN),
        None,
        Some(body),
        &[],
    )
    .await
}

async fn status_of(app: &TestApp, code: &str) -> Value {
    let r = app
        .call_with(
            Method::GET,
            "/v1/admin/catalog/providers",
            Some(TOK_ADMIN),
            None,
            None,
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["provider"] == code)
        .unwrap_or_else(|| panic!("нет источника {code}"))
        .clone()
}

#[sqlx::test]
async fn an_admin_switches_a_source_off_and_back_to_the_env_default(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("CATALOG_PROVIDERS", "shikimori,kitsu")]).await;
    assert!(app.providers.is_enabled("kitsu"));
    let st = status_of(&app, "kitsu").await;
    assert_eq!(
        (st["enabled"].as_bool(), st["default_enabled"].as_bool()),
        (Some(true), Some(true))
    );

    let r = put(&app, "kitsu", json!({ "enabled": false })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(!app.providers.is_enabled("kitsu"));
    assert!(app.providers.get("kitsu").is_none());
    assert!(
        app.providers.all().iter().all(|p| p.code() != "kitsu"),
        "выключенный не участвует ни в одном запросе"
    );
    assert!(
        !app.providers
            .with(|c| c.search)
            .iter()
            .any(|p| p.code() == "kitsu")
    );
    assert!(!app.providers.config().enabled_codes().contains(&"kitsu"));
    // счётчики и возможности выключенного источника остаются видны
    let st = status_of(&app, "kitsu").await;
    assert_eq!(
        (st["enabled"].as_bool(), st["default_enabled"].as_bool()),
        (Some(false), Some(true))
    );
    assert!(st["health"].is_object() && st["capabilities"].is_object());
    assert_eq!(
        app.count(
            "select count(*) from catalog.provider_switches where code = 'kitsu' and not enabled"
        )
        .await,
        1
    );

    // null снимает переключатель: снова значение из `.env`
    let r = put(&app, "kitsu", json!({ "enabled": null })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(app.providers.is_enabled("kitsu"));
    assert_eq!(
        app.count("select count(*) from catalog.provider_switches")
            .await,
        0
    );
}

#[sqlx::test]
async fn a_source_that_env_leaves_off_can_be_switched_on_without_a_restart(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("CATALOG_PROVIDERS", "shikimori")]).await;
    assert!(!app.providers.is_enabled("yummyanime"));
    let st = status_of(&app, "yummyanime").await;
    assert_eq!(
        (st["enabled"].as_bool(), st["default_enabled"].as_bool()),
        (Some(false), Some(false))
    );
    assert!(
        st["unavailable"].is_null(),
        "допущен политикой и без ключей: включить можно"
    );

    let r = put(&app, "yummyanime", json!({ "enabled": true })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(
        app.providers.is_enabled("yummyanime"),
        "провайдер создан заранее, включение без пересборки"
    );
    assert!(app.providers.get("yummyanime").is_some());
    assert!(
        app.providers
            .config()
            .enabled_codes()
            .contains(&"yummyanime")
    );
}

#[sqlx::test]
async fn a_source_the_policy_forbids_or_without_credentials_cannot_be_switched_on(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("CATALOG_PROVIDERS", "shikimori")]).await;
    // AniList и MAL: политика не допускает; Annict допущен, но без токена
    for (code, why) in [
        ("anilist", "policy"),
        ("mal", "policy"),
        ("annict", "credentials"),
    ] {
        let st = status_of(&app, code).await;
        assert_eq!(st["unavailable"], why, "{code}");
        let r = put(&app, code, json!({ "enabled": true })).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{code}: {:?}", r.body);
        assert!(!app.providers.is_enabled(code), "{code}");
    }
    assert_eq!(
        app.count("select count(*) from catalog.provider_switches")
            .await,
        0
    );
    // выключить недоступный можно (он и так выключен): это не ошибка
    assert_eq!(
        put(&app, "anilist", json!({ "enabled": false }))
            .await
            .status,
        StatusCode::OK
    );
    // неизвестный код и лишние поля
    assert_eq!(
        put(&app, "nothing", json!({ "enabled": true }))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert!(
        put(&app, "kitsu", json!({ "enabled": true, "x": 1 }))
            .await
            .status
            .is_client_error()
    );
}

#[sqlx::test]
async fn a_switch_written_to_the_table_is_picked_up_by_another_process(pool: PgPool) {
    let app = TestApp::with_vars(pool.clone(), &[("CATALOG_PROVIDERS", "shikimori,kitsu")]).await;
    // «второй процесс» (воркер): своя конфигурация и свои флаги, общая только БД
    let other = anime_api::services::providers::ProvidersConfig::from_lookup(&|k| {
        (k == "CATALOG_PROVIDERS").then(|| "shikimori,kitsu".to_string())
    })
    .unwrap();
    assert_eq!(other.enabled_codes(), vec!["shikimori", "kitsu"]);

    sqlx::query("insert into catalog.provider_switches (code, enabled) values ('kitsu', false), ('yummyanime', true)")
        .execute(&pool)
        .await
        .unwrap();
    anime_api::services::providers::switches::apply(&pool, &other)
        .await
        .unwrap();
    assert_eq!(other.enabled_codes(), vec!["shikimori", "yummyanime"]);
    // строка в таблице недоступному источнику не помогает
    sqlx::query("insert into catalog.provider_switches (code, enabled) values ('anilist', true)")
        .execute(&pool)
        .await
        .unwrap();
    anime_api::services::providers::switches::apply(&pool, &other)
        .await
        .unwrap();
    assert!(!other.enabled_codes().contains(&"anilist"));
    // снятое переключение возвращает значение из `.env`
    sqlx::query("delete from catalog.provider_switches")
        .execute(&pool)
        .await
        .unwrap();
    anime_api::services::providers::switches::apply(&pool, &other)
        .await
        .unwrap();
    assert_eq!(other.enabled_codes(), vec!["shikimori", "kitsu"]);
    drop(app);
}

#[sqlx::test]
async fn switching_is_audited_and_admin_only(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("CATALOG_PROVIDERS", "shikimori,kitsu")]).await;
    assert_eq!(
        put(&app, "kitsu", json!({ "enabled": false })).await.status,
        StatusCode::OK
    );
    let (actor, action, before, after): (String, String, Option<Value>, Option<Value>) = sqlx::query_as(
        "select actor_id, action, before_data, after_data from hub.audit_log where action = 'catalog.provider_switch'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        (actor.as_str(), action.as_str()),
        ("admin:ops", "catalog.provider_switch")
    );
    assert_eq!(before.unwrap()["enabled"], true);
    assert_eq!(after.unwrap()["switch"], false);

    // бот (scope bot) и аноним переключать не могут
    let r = app
        .call_with(
            Method::PUT,
            "/v1/admin/catalog/providers/kitsu",
            Some(TOK_DIARY),
            None,
            Some(json!({ "enabled": true })),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = app
        .call_with(
            Method::PUT,
            "/v1/admin/catalog/providers/kitsu",
            None,
            None,
            Some(json!({ "enabled": true })),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(!app.providers.is_enabled("kitsu"));
}

#[sqlx::test]
async fn requests_are_counted_per_day_separately_for_the_worker_and_for_users(pool: PgPool) {
    use anime_api::services::providers::Call;
    let mock = common::shiki::MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let shiki = app.providers.get("shikimori").unwrap();
    // воркер: два запроса, пользователь: один
    for _ in 0..2 {
        let _ = shiki.list_popular(Call::worker(), 1).await;
    }
    let _ = shiki.search(Call::api(), "frieren", 5).await;
    let st = status_of(&app, "shikimori").await;
    let days = st["health"]["calls_by_day"].as_array().unwrap();
    assert_eq!(days.len(), 7, "последние семь дней, новые первыми");
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    assert_eq!(days[0]["day"], today);
    assert_eq!(
        (days[0]["worker"].as_u64(), days[0]["api"].as_u64()),
        (Some(2), Some(1))
    );
    assert_eq!(days[1]["worker"], 0);
}

async fn feature(app: &TestApp, key: &str) -> Value {
    let r = app
        .call_with(
            Method::GET,
            "/v1/admin/features",
            Some(TOK_ADMIN),
            None,
            None,
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == key)
        .unwrap_or_else(|| panic!("нет функции {key}"))
        .clone()
}

async fn put_feature(app: &TestApp, key: &str, body: Value) -> Resp {
    app.call_with(
        Method::PUT,
        &format!("/v1/admin/features/{key}"),
        Some(TOK_ADMIN),
        None,
        Some(body),
        &[],
    )
    .await
}

#[sqlx::test]
async fn a_feature_flag_is_switched_from_the_admin_and_goes_back_to_env(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("DUB_SUBSCRIPTIONS_ENABLED", "false")]).await;
    let f = feature(&app, "dub_subscriptions").await;
    assert_eq!(
        (f["enabled"].as_bool(), f["default_enabled"].as_bool()),
        (Some(false), Some(false))
    );
    assert!(!app.providers.config().dub_subscriptions.get());

    let r = put_feature(&app, "dub_subscriptions", json!({ "enabled": true })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(app.providers.config().dub_subscriptions.get());
    let f = feature(&app, "dub_subscriptions").await;
    assert_eq!(
        (f["enabled"].as_bool(), f["default_enabled"].as_bool()),
        (Some(true), Some(false))
    );
    assert_eq!(
        app.count("select count(*) from hub.audit_log where action = 'feature.switch'")
            .await,
        1
    );

    assert_eq!(
        put_feature(&app, "dub_subscriptions", json!({ "enabled": null }))
            .await
            .status,
        StatusCode::OK
    );
    assert!(!app.providers.config().dub_subscriptions.get());
    assert_eq!(app.count("select count(*) from hub.feature_flags").await, 0);

    assert_eq!(
        put_feature(&app, "nothing", json!({ "enabled": true }))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    // бот переключать не может
    let r = app
        .call_with(
            Method::PUT,
            "/v1/admin/features/dub_subscriptions",
            Some(TOK_DIARY),
            None,
            Some(json!({ "enabled": true })),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert!(!app.providers.config().dub_subscriptions.get());
}

#[sqlx::test]
async fn env_values_are_moved_into_the_admin_once_and_the_variables_can_then_be_removed(
    pool: PgPool,
) {
    use anime_api::services::providers::{ProvidersConfig, switches};
    let cfg = |vars: &'static [(&'static str, &'static str)]| {
        ProvidersConfig::from_lookup(&|k| {
            vars.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        })
        .unwrap()
    };
    // старый .env: источники и флаг озвучки заданы переменными
    let old = cfg(&[
        ("CATALOG_PROVIDERS", "shikimori,kitsu,yummyanime"),
        ("DUB_SUBSCRIPTIONS_ENABLED", "true"),
    ]);
    assert!(
        switches::seed_from_env(&pool, &old).await.unwrap(),
        "первый запуск переносит"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "select count(*) from catalog.provider_switches where enabled and updated_by = 'env'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        3
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "select count(*) from hub.feature_flags where key = 'dub_subscriptions' and enabled"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    // повторный запуск ничего не делает, даже если .env изменился
    assert!(
        !switches::seed_from_env(&pool, &cfg(&[("CATALOG_PROVIDERS", "shikimori")]))
            .await
            .unwrap()
    );

    // переменные удалены: процесс стартует с умолчаниями, но переключатели из БД возвращают то, что было включено
    let bare = cfg(&[]);
    assert_eq!(bare.enabled_codes(), vec!["shikimori"]);
    assert!(!bare.dub_subscriptions.get());
    switches::apply(&pool, &bare).await.unwrap();
    assert_eq!(
        bare.enabled_codes(),
        vec!["shikimori", "kitsu", "yummyanime"]
    );
    assert!(bare.dub_subscriptions.get());
}

#[sqlx::test]
async fn seeding_never_overwrites_a_switch_the_admin_already_set_and_skips_unavailable_sources(
    pool: PgPool,
) {
    use anime_api::services::providers::{ProvidersConfig, switches};
    sqlx::query("insert into catalog.provider_switches (code, enabled, updated_by) values ('kitsu', false, 'admin:ops')")
        .execute(&pool)
        .await
        .unwrap();
    // anilist в списке, но политика его не допускает: переносить нечего
    let cfg = ProvidersConfig::from_lookup(&|k| {
        (k == "CATALOG_PROVIDERS").then(|| "shikimori,kitsu,anilist".to_string())
    })
    .unwrap();
    assert!(switches::seed_from_env(&pool, &cfg).await.unwrap());
    let rows: Vec<(String, bool)> =
        sqlx::query_as("select code, enabled from catalog.provider_switches order by code")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![
            ("kitsu".to_string(), false),
            ("shikimori".to_string(), true)
        ]
    );
}
