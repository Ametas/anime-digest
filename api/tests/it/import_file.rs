//! Импорт из файла (MyAnimeList XML): загрузка, разбор, снимок, сопоставление через пространство Shikimori, правила импорта,
//! нечитаемый файл, тариф, одна активная задача, большой файл. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use std::io::Write;

use anime_api::{
    jobs::import::{self, ImportConfig},
    services::{
        catalog::ingest,
        providers::{NameEntry, NameKind, ReleaseStatus, SourceTitle},
    },
};
use axum::http::StatusCode;
use common::{TOK_DIARY, TestApp};
use flate2::{Compression, write::GzEncoder};
use serde_json::Value;
use sqlx::PgPool;

const U: i64 = 9901;

fn cfg() -> ImportConfig {
    ImportConfig {
        batch: 3,
        lease_secs: 60.0,
        retry_delay_secs: 0.0,
        max_failures: 3,
    }
}

fn item(id: i64, status: &str, eps: i64, score: i64, comment: &str) -> String {
    format!(
        "<anime><series_animedb_id>{id}</series_animedb_id><series_title><![CDATA[T {id}]]></series_title><my_watched_episodes>{eps}</my_watched_episodes><my_score>{score}</my_score><my_status>{status}</my_status><my_comments><![CDATA[{comment}]]></my_comments></anime>"
    )
}

fn export(items: &[String]) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?><myanimelist><myinfo><user_export_type>1</user_export_type></myinfo>{}</myanimelist>",
        items.concat()
    )
    .into_bytes()
}

fn gz(data: &[u8]) -> Vec<u8> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

/// Тайтл уже в каталоге (запись Shikimori принята): импорту не нужно ходить к Shikimori за сведениями.
async fn seed_title(app: &TestApp, mal_id: i64, adult: bool) {
    let rec = SourceTitle {
        provider: "shikimori".into(),
        external_id: mal_id.to_string(),
        names: vec![NameEntry {
            name: format!("Title {mal_id}"),
            kind: NameKind::Orig,
            lang: None,
        }],
        kind: Some("tv".into()),
        release_status: Some(ReleaseStatus::Released),
        episodes_total: Some(12),
        adult: Some(adult),
        ..Default::default()
    };
    let enabled = |p: &str| app.providers.is_enabled(p);
    ingest::ingest_title(&app.pool, app.providers.config(), &enabled, &rec)
        .await
        .unwrap();
}

async fn pro(app: &TestApp) {
    app.user_id(U).await;
    assert_eq!(app.grant_pro(U, 30).await.status, StatusCode::OK);
}

async fn upload(app: &TestApp, name: &str, body: Vec<u8>) -> common::Resp {
    app.post_raw(
        &format!("/v1/me/diary/imports/file?name={name}"),
        TOK_DIARY,
        U,
        body,
    )
    .await
}

async fn drain(app: &TestApp) {
    for _ in 0..30 {
        if import::run_pending(&app.pool, &app.providers, &cfg())
            .await
            .unwrap()
            == 0
        {
            return;
        }
    }
}

async fn job(app: &TestApp, id: &str) -> Value {
    let r = app
        .get(&format!("/v1/me/diary/imports/{id}"), TOK_DIARY, U)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

#[sqlx::test]
async fn a_mal_xml_file_is_imported_by_mal_ids_with_all_import_rules(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    pro(&app).await;
    for id in 1..=5 {
        seed_title(&app, id, false).await;
    }
    seed_title(&app, 6, true).await; // хентай: пропускается
    // 404 нет в каталоге и у Shikimori (источник в тесте недоступен): «не найдено» решает воркер
    let body = export(&[
        item(1, "Watching", 5, 8, "note one"),
        item(2, "Plan to Watch", 0, 0, ""),
        item(3, "Completed", 12, 10, ""),
        item(4, "On-Hold", 4, 6, ""),
        item(5, "Dropped", 2, 2, ""),
        item(6, "Completed", 12, 9, ""),
        item(1, "Completed", 12, 9, "дубль id"),
    ]);

    let r = upload(&app, "animelist_2026.xml", gz(&body)).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(r.body["source"], "file");
    assert_eq!(r.body["username"], "animelist_2026.xml");
    assert_eq!(r.body["status"], "queued");
    assert_eq!(r.body["total"], 6, "дубль id отброшен: {:?}", r.body);
    let id = r.body["id"].as_str().unwrap().to_string();

    drain(&app).await;
    let j = job(&app, &id).await;
    assert_eq!(j["status"], "done", "{j}");
    assert_eq!(
        (j["added"].as_i64(), j["skipped_adult"].as_i64()),
        (Some(5), Some(1)),
        "{j}"
    );

    type Row = (String, String, i32, Option<i16>, Option<String>);
    let rows: Vec<Row> = sqlx::query_as(
        "select x.external_id, e.status, e.progress, e.rating, e.note from diary.entries e
         join catalog.title_external_ids x on x.title_id = e.title_id and x.provider = 'shikimori'
         order by x.external_id::int",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    type Got<'a> = (&'a str, &'a str, i32, Option<i16>, Option<&'a str>);
    let got: Vec<Got> = rows
        .iter()
        .map(|(a, b, c, d, e)| (a.as_str(), b.as_str(), *c, *d, e.as_deref()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("1", "watching", 5, Some(8), Some("note one")),
            ("2", "planned", 0, None, None),
            ("3", "completed", 12, Some(10), None),
            ("4", "on_hold", 4, Some(6), None),
            ("5", "dropped", 2, Some(2), None),
        ]
    );

    // повторная загрузка того же файла: ничего нового, всё «уже было»
    let again = upload(&app, "again.xml", body).await;
    assert_eq!(again.status, StatusCode::ACCEPTED, "{:?}", again.body);
    drain(&app).await;
    let j2 = job(&app, again.body["id"].as_str().unwrap()).await;
    assert_eq!(
        (j2["added"].as_i64(), j2["skipped"].as_i64()),
        (Some(0), Some(5)),
        "{j2}"
    );
}

#[sqlx::test]
async fn an_unreadable_file_becomes_a_failed_job_with_a_clear_code(pool: PgPool) {
    let app = TestApp::new(pool).await;
    pro(&app).await;
    let cases: [(&str, Vec<u8>, &str); 4] = [
        ("garbage.txt", b"hello".to_vec(), "file_not_mal_xml"),
        (
            "manga.xml",
            b"<myanimelist><myinfo><user_export_type>2</user_export_type></myinfo></myanimelist>"
                .to_vec(),
            "file_not_anime",
        ),
        ("empty.xml", export(&[]), "empty_list"),
        (
            "bomb.xml.gz",
            gz(&vec![b'a'; 70 * 1024 * 1024]),
            "file_too_big",
        ),
    ];
    for (name, body, code) in cases {
        let r = upload(&app, name, body).await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{name}: {:?}", r.body);
        assert_eq!(
            (r.body["status"].as_str(), r.body["error"].as_str()),
            (Some("failed"), Some(code)),
            "{name}: {:?}",
            r.body
        );
        assert_eq!(r.body["total"], 0);
    }
    // неудачные загрузки не мешают следующей: активной задачи нет
    let ok = upload(&app, "ok.xml", export(&[item(1, "Completed", 1, 5, "")])).await;
    assert_eq!(ok.body["status"], "queued", "{:?}", ok.body);
}

#[sqlx::test]
async fn the_file_import_needs_the_plan_and_allows_one_active_job_and_big_files(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(U).await;
    // тариф без импорта
    sqlx::query("update billing.plan_features set enabled = false where plan_code = 'free' and feature_key = 'diary.import'")
        .execute(&app.pool)
        .await
        .unwrap();
    let r = upload(&app, "a.xml", export(&[item(1, "Completed", 1, 5, "")])).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "feature_disabled"),
        "{:?}",
        r.body
    );

    assert_eq!(app.grant_pro(U, 30).await.status, StatusCode::OK);
    // файл заметно больше общего предела тела запроса (2 МБ): примерно 3 МБ записей
    let comment = "x".repeat(900);
    let items: Vec<String> = (1..=3000)
        .map(|i| item(i, "Completed", 1, 5, &comment))
        .collect();
    let big = export(&items);
    assert!(big.len() > 2 * 1024 * 1024, "{}", big.len());
    let r = upload(&app, "big.xml", big).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(r.body["total"], 3000);

    // пока задача активна, вторая не принимается
    let second = upload(&app, "b.xml", export(&[item(1, "Completed", 1, 5, "")])).await;
    assert_eq!(
        (second.status, second.code()),
        (StatusCode::CONFLICT, "conflict"),
        "{:?}",
        second.body
    );

    // выше 20 МБ — отказ до разбора (предел тела запроса; чуть выше 20 МБ — 400 из самого обработчика)
    let huge = app
        .post_raw(
            "/v1/me/diary/imports/file",
            TOK_DIARY,
            U,
            vec![b' '; 21 * 1024 * 1024],
        )
        .await;
    assert_eq!(
        huge.status,
        StatusCode::PAYLOAD_TOO_LARGE,
        "{:?}",
        huge.body
    );
}
