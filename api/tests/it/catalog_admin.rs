//! Админка каталога через HTTP: здоровье источников, карантин, ручные закрепление и разрыв, удаление данных источника.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::{
    catalog::{
        franchise_link,
        ingest::{self, Outcome, QuarantineKind},
    },
    providers::{BadRecord, CrossId, NameEntry, NameKind, ReleaseStatus, SourceTitle},
};
use axum::http::{Method, StatusCode};
use common::{TOK_ADMIN, TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::{Value, json};
use sqlx::PgPool;

const PROVIDERS: &[(&str, &str)] = &[
    ("CATALOG_PROVIDERS", "shikimori,anilibria"),
    ("CATALOG_ALLOW_UNCONFIRMED", "true"),
    // карантин «неизвестный тайтл» возникает у источника, который не создаёт тайтлов (по умолчанию AniLiberty их создаёт)
    ("ANILIBRIA_CAN_CREATE", "false"),
];

async fn admin(app: &TestApp, method: Method, path: &str, body: Option<Value>) -> common::Resp {
    app.call(method, path, Some(TOK_ADMIN), None, body).await
}

fn liberty(id: &str, shikimori: &str) -> SourceTitle {
    SourceTitle {
        provider: "anilibria".into(),
        external_id: id.into(),
        names: vec![NameEntry {
            name: format!("Liberty {id}"),
            kind: NameKind::Orig,
            lang: None,
        }],
        release_status: Some(ReleaseStatus::Released),
        cross_ids: vec![CrossId {
            provider: "shikimori".into(),
            id: shikimori.into(),
        }],
        ..Default::default()
    }
}

async fn ingest_liberty(app: &TestApp, r: &SourceTitle) -> Outcome {
    let enabled = |p: &str| app.providers.is_enabled(p);
    ingest::ingest_title(&app.pool, app.providers.config(), &enabled, r)
        .await
        .unwrap()
}

#[sqlx::test]
async fn health_shows_every_provider_and_needs_the_admin_scope(pool: PgPool) {
    let app = TestApp::with_vars(pool, PROVIDERS).await;
    let denied = app
        .call(
            Method::GET,
            "/v1/admin/catalog/providers",
            Some(TOK_DIARY),
            None,
            None,
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);

    let r = admin(&app, Method::GET, "/v1/admin/catalog/providers", None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let list = r.body["providers"].as_array().unwrap();
    let by = |code: &str| {
        list.iter()
            .find(|p| p["provider"] == code)
            .unwrap_or_else(|| panic!("{code} missing"))
    };
    assert_eq!(by("shikimori")["enabled"], true);
    assert_eq!(by("shikimori")["health"]["breaker"], "closed");
    assert_eq!(by("anilibria")["enabled"], true);
    assert_eq!(
        by("anilist")["enabled"],
        false,
        "выключенные видны, но без состояния"
    );
    assert!(by("mal")["health"].is_null());
    assert_eq!(by("anilibria")["capabilities"]["schedule_ru_dub"], true);
    assert!(
        !r.body.to_string().to_lowercase().contains("client_id"),
        "секреты и ключи не попадают в ответ"
    );
}

#[sqlx::test]
async fn quarantine_shows_the_source_record_and_the_titles_it_conflicts_with(pool: PgPool) {
    let app = TestApp::with_vars(pool, PROVIDERS).await;
    let title: i64 = sqlx::query_scalar(
        "insert into catalog.titles (shikimori_id, name_orig, name_ru, kind, release_status, aired_on, synced_at)
         values (5001, 'Known', 'Известный', 'tv', 'released', date '2019-04-01', now()) returning id",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let payload = json!({
        "names": [{"name": "Запись источника", "kind": "main"}, {"name": "Source record", "kind": "orig"}],
        "kind": "tv", "year": 2020, "episodes_total": 12, "url": "https://example.org/t/1",
        "age_rating": "R16_PLUS", "cross_ids": [{"provider": "mal", "id": "999"}]
    });
    sqlx::query(
        "insert into catalog.quarantine (provider, media_type, external_id, kind, detail, candidates, payload)
         values ('anilibria', 'anime', '1807', 'id_conflict', 'cross ids point to different titles', $1, $2)",
    )
    .bind(json!([{"title_id": title}]))
    .bind(payload)
    .execute(&app.pool)
    .await
    .unwrap();
    let list = admin(&app, Method::GET, "/v1/admin/catalog/quarantine", None).await;
    assert_eq!(list.status, StatusCode::OK, "{:?}", list.body);
    let item = &list.body["items"][0];
    let source = &item["source"];
    assert_eq!(source["name"], "Запись источника", "{source}");
    assert_eq!(source["name_orig"], "Source record");
    assert_eq!(
        (
            source["kind"].as_str(),
            source["year"].as_i64(),
            source["episodes_total"].as_i64()
        ),
        (Some("tv"), Some(2020), Some(12))
    );
    assert_eq!(source["cross_ids"], json!(["mal:999"]));
    let cand = &item["candidate_titles"][0];
    assert_eq!(
        (
            cand["title_id"].as_i64(),
            cand["name"].as_str(),
            cand["year"].as_i64()
        ),
        (Some(title), Some("Известный"), Some(2019))
    );
    assert!(
        item.get("payload").is_none(),
        "сырой ответ источника наружу не отдаётся"
    );
}

#[sqlx::test]
async fn quarantine_is_listed_and_can_be_ignored_with_audit(pool: PgPool) {
    let app = TestApp::with_vars(pool, PROVIDERS).await;
    ingest::ingest_bad(
        &app.pool,
        "anilibria",
        &BadRecord {
            external_id: Some("77".into()),
            error: "no name".into(),
            payload: json!({"id": 77}),
        },
    )
    .await
    .unwrap();
    let list = admin(&app, Method::GET, "/v1/admin/catalog/quarantine", None).await;
    assert_eq!(list.status, StatusCode::OK, "{:?}", list.body);
    assert_eq!(list.body["open_total"], 1);
    let item = &list.body["items"][0];
    assert_eq!(
        (item["provider"].as_str(), item["kind"].as_str()),
        (Some("anilibria"), Some("parse_error"))
    );
    let id = item["id"].as_i64().unwrap();

    let bad = admin(
        &app,
        Method::GET,
        "/v1/admin/catalog/quarantine?status=weird",
        None,
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);

    let path = format!("/v1/admin/catalog/quarantine/{id}/ignore");
    assert_eq!(
        admin(&app, Method::POST, &path, None).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        admin(&app, Method::POST, &path, None).await.status,
        StatusCode::NOT_FOUND,
        "закрытую запись второй раз не закрыть"
    );
    let open = admin(&app, Method::GET, "/v1/admin/catalog/quarantine", None).await;
    assert_eq!(open.body["open_total"], 0);
    let ignored = admin(
        &app,
        Method::GET,
        "/v1/admin/catalog/quarantine?status=ignored&provider=anilibria",
        None,
    )
    .await;
    assert_eq!(ignored.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        app.count("select count(*) from hub.audit_log where action = 'catalog.quarantine.ignore'")
            .await,
        1
    );
}

#[sqlx::test]
async fn pin_unlink_and_purge_work_through_http(pool: PgPool) {
    let app = TestApp::with_vars(pool, PROVIDERS).await;
    let a = app
        .seed(&Fixture::new(1, "Alpha", "Альфа", "released"))
        .await;
    let _b = app.seed(&Fixture::new(2, "Beta", "Бета", "released")).await;

    // AniLiberty не создаёт тайтлов и не знает чужого id: уходит в карантин
    let rec = liberty("500", "999999");
    assert_eq!(
        ingest_liberty(&app, &rec).await,
        Outcome::Quarantined(QuarantineKind::UnknownEntity)
    );

    // проверки входа
    for (body, status) in [
        (
            json!({"provider": "nope", "external_id": "500", "title_id": a}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"provider": "anilibria", "external_id": " ", "title_id": a}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"provider": "anilibria", "external_id": "500", "title_id": 424242}),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let r = admin(&app, Method::POST, "/v1/admin/catalog/pins", Some(body)).await;
        assert_eq!(r.status, status, "{:?}", r.body);
    }

    let ok = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/pins",
        Some(json!({"provider": "anilibria", "external_id": "500", "title_id": a, "note": "вручную"})),
    )
    .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT, "{:?}", ok.body);
    let mapped: Option<i64> = sqlx::query_scalar("select title_id from catalog.title_external_ids where provider = 'anilibria' and external_id = '500'")
        .fetch_optional(&app.pool)
        .await
        .unwrap();
    assert_eq!(mapped, Some(a));
    assert_eq!(
        app.count("select count(*) from catalog.quarantine where status = 'open'")
            .await,
        0,
        "закрепление закрывает карантин"
    );

    // у тайтла уже есть другой id этого провайдера: конфликт, а не тихая перезапись
    let conflict = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/pins",
        Some(json!({"provider": "anilibria", "external_id": "501", "title_id": a})),
    )
    .await;
    assert_eq!(conflict.status, StatusCode::CONFLICT, "{:?}", conflict.body);

    // разрыв: возвращает тайтл; повтор — пусто
    let unlink = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/unlink",
        Some(json!({"provider": "anilibria", "external_id": "500"})),
    )
    .await;
    assert_eq!(unlink.status, StatusCode::OK);
    assert_eq!(unlink.body["title_id"], a);
    let again = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/unlink",
        Some(json!({"provider": "anilibria", "external_id": "500"})),
    )
    .await;
    assert!(again.body["title_id"].is_null());

    // удаление данных источника: нужно подтверждение кодом
    let wrong = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/providers/shikimori/purge",
        Some(json!({"confirm": "anilibria"})),
    )
    .await;
    assert_eq!(wrong.status, StatusCode::BAD_REQUEST);
    let titles_before = app.count("select count(*) from catalog.titles").await;
    let purge = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/providers/shikimori/purge",
        Some(json!({"confirm": "shikimori"})),
    )
    .await;
    assert_eq!(purge.status, StatusCode::OK, "{:?}", purge.body);
    assert_eq!(purge.body["rebuilt_titles"], 2);
    assert_eq!(
        app.count("select count(*) from catalog.titles").await,
        titles_before,
        "тайтлы и их id остаются: на них ссылается дневник"
    );
    assert_eq!(
        app.count("select count(*) from catalog.source_records where provider = 'shikimori'")
            .await,
        0
    );
    for action in ["catalog.pin", "catalog.unlink", "catalog.purge_provider"] {
        let n: i64 = sqlx::query_scalar("select count(*) from hub.audit_log where action = $1")
            .bind(action)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(n, 1, "{action} пишется в аудит");
    }
}

#[sqlx::test]
async fn franchise_coverage_counts_visible_titles_flags_and_needs_the_admin_scope(pool: PgPool) {
    let app = TestApp::with_vars(pool, PROVIDERS).await;
    let mut ids = Vec::new();
    for (i, kind) in ["tv", "tv", "ova", "tv"].into_iter().enumerate() {
        let id = app
            .seed(&Fixture::new(9000 + i as i64, "T", "Т", "released"))
            .await;
        sqlx::query("update catalog.titles set kind = $2 where id = $1")
            .bind(id)
            .bind(kind)
            .execute(&app.pool)
            .await
            .unwrap();
        ids.push(id);
    }
    // франшиза из трёх тайтлов (у одного признак побочной истории неизвестен) и один одиночный ТВ-сериал
    let mut tx = app.pool.begin().await.unwrap();
    franchise_link::link(&mut tx, "shikimori", "cov", &ids[..3])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query("update catalog.franchise_titles set side_story = (title_id = $1) where title_id = any($2) and title_id <> $3")
        .bind(ids[2])
        .bind(&ids[..3])
        .bind(ids[1])
        .execute(&app.pool)
        .await
        .unwrap();

    // у одиночного сериала запись Shikimori называет франшизу, которую каталог знает: привязка потеряна при раннем импорте
    sqlx::query("update catalog.source_records set payload = payload || '{\"franchise\": \"cov\"}'::jsonb where provider = 'shikimori' and title_id = $1")
        .bind(ids[3])
        .execute(&app.pool)
        .await
        .unwrap();

    let denied = app
        .call(
            Method::GET,
            "/v1/admin/catalog/franchise-coverage",
            Some(TOK_DIARY),
            None,
            None,
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    let r = admin(
        &app,
        Method::GET,
        "/v1/admin/catalog/franchise-coverage",
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let b = &r.body;
    assert_eq!(
        [
            &b["titles"],
            &b["with_franchise"],
            &b["alone"],
            &b["alone_tv"],
            &b["franchises"],
            &b["multi"],
            &b["multi_titles"],
        ]
        .map(|v| v.as_i64().unwrap()),
        [4, 3, 1, 1, 1, 1, 3],
        "{b}"
    );
    assert_eq!(
        [
            &b["flag_main"],
            &b["flag_side"],
            &b["flag_unknown"],
            &b["multi_with_unknown"]
        ]
        .map(|v| v.as_i64().unwrap()),
        [1, 1, 1, 1],
        "{b}"
    );
    assert_eq!(
        [
            &b["alone_with_slug"],
            &b["alone_with_slug_tv"],
            &b["alone_slug_known"]
        ]
        .map(|v| v.as_i64().unwrap()),
        [1, 1, 1],
        "{b}"
    );
    let shiki = b["by_provider"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["provider"] == "shikimori")
        .unwrap();
    assert_eq!(shiki["titles"], 4);
    assert_eq!(shiki["franchise_keys"], 1);
}

#[sqlx::test]
async fn vibix_settings_are_admin_only_validated_and_audited(pool: PgPool) {
    let app = TestApp::with_vars(pool, PROVIDERS).await;
    let path = "/v1/admin/catalog/vibix";
    let initial = json!({"enabled":true,"page_size":100,"interval_secs":60});
    let changed = json!({"enabled":false,"page_size":25,"interval_secs":300});
    for method in [Method::GET, Method::PUT] {
        let response = app
            .call(method, path, Some(TOK_DIARY), None, Some(changed.clone()))
            .await;
        assert_eq!(response.status, StatusCode::FORBIDDEN);
    }
    assert_eq!(admin(&app, Method::GET, path, None).await.body, initial);
    for (field, value) in [
        ("page_size", 0),
        ("page_size", 101),
        ("interval_secs", 29),
        ("interval_secs", 86401),
    ] {
        let mut bad = changed.clone();
        bad[field] = json!(value);
        assert_eq!(
            admin(&app, Method::PUT, path, Some(bad)).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        admin(&app, Method::PUT, path, Some(changed.clone()))
            .await
            .body,
        changed
    );
    assert_eq!(admin(&app, Method::GET, path, None).await.body, changed);
    let audit: Vec<(Value, Value)> = sqlx::query_as(
        "select before_data, after_data from hub.audit_log where action='catalog.vibix_settings'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(audit, vec![(initial, changed)]);
}
