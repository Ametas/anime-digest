//! Теги каталога (R10, пилот) через HTTP под админской сессией: выборка, запрос к модели (словарь и кэш-точка), фон и счётчики, суточный предел,
//! проверка владельцем, метрики. Поставщик моделей — сервер-заглушка. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

mod common;

use std::time::Duration;

use anime_api::services::tags::{runs, vocab::VOCAB_VERSION};
use axum::http::StatusCode;
use common::admin_rig::{Rig, SONNET, anthropic};
use common::mock::Reply;
use common::{TOK_ADMIN, TestApp, admin_rig};
use serde_json::{Value, json};
use sqlx::PgPool;

fn usage() -> Value {
    json!({"input_tokens": 1000, "output_tokens": 200, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0})
}

/// Хороший ответ модели: два флага и два уровня.
fn good() -> Reply {
    anthropic(
        r#"{"unknown": false, "vibe": "Мрачная фантастика про петли времени", "extra": ["микроволновка"],
            "tags": [{"tag": "time_loop", "confidence": 0.9, "source": "text"},
                     {"tag": "mystery", "confidence": 0.8, "source": "memory"},
                     {"tag": "fanservice", "level": 0, "confidence": 0.9, "source": "text"},
                     {"tag": "darkness", "level": 2, "confidence": 0.7, "source": "text"},
                     {"tag": "made_up_tag", "confidence": 1}]}"#,
        usage(),
    )
}

async fn rig(pool: PgPool, extra: &[(&str, &str)]) -> Rig {
    admin_rig::rig(pool, extra).await
}

/// Ждём конца фонового прогона.
async fn finished(rig: &Rig, id: i64) -> Value {
    for _ in 0..100 {
        let r = rig.get(&format!("/v1/admin/tags/runs/{id}")).await;
        if r.body["status"] != "running" {
            return r.body;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("прогон не закончился");
}

async fn start(rig: &Rig, body: Value) -> Value {
    let r = rig.post("/v1/admin/tags/runs", body).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body
}

async fn diary(rig: &Rig, n: i64) {
    for i in 0..n {
        rig.seed_diary(6000 + i, &format!("Diary {i}"), &format!("Дневник {i}"), 8)
            .await;
    }
}

/// Тайтл каталога с описанием, видимый и популярный: годится в случайную выборку.
async fn catalog_title(rig: &Rig, shiki: i64, members: i32) -> i64 {
    let id = rig
        .app
        .seed(&common::shiki::Fixture::new(
            shiki,
            &format!("Cat {shiki}"),
            &format!("Каталог {shiki}"),
            "released",
        ))
        .await;
    sqlx::query("update catalog.titles set description = $2, kind = 'tv', members = $3 where id = $1")
        .bind(id)
        .bind("Длинное описание тайтла, которого хватает для разметки: герои, сюжет, мир и всё остальное, что надо знать.")
        .bind(members)
        .execute(&rig.app.pool)
        .await
        .unwrap();
    id
}

#[sqlx::test]
async fn the_tags_tool_is_admin_session_only_and_describes_itself(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("ANTHROPIC_API_KEY", "k")]).await;
    let r = app
        .call(
            axum::http::Method::GET,
            "/v1/admin/tags",
            Some(TOK_ADMIN),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);

    let rig = rig(app.pool.clone(), &[]).await;
    let r = rig.get("/v1/admin/tags").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["vocab_version"], VOCAB_VERSION);
    assert!(
        r.body["models"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m == SONNET)
    );
    assert_eq!(r.body["titles_left_today"], 600);
    let vocab = r.body["vocabulary"].as_array().unwrap();
    assert!(
        vocab
            .iter()
            .any(|v| v["key"] == "isekai" && v["kind"] == "flag")
    );
    assert!(
        vocab
            .iter()
            .any(|v| v["key"] == "fanservice" && v["kind"] == "level")
    );
}

#[sqlx::test]
async fn a_run_tags_the_sample_in_the_background_with_the_vocabulary_cached_and_costs_counted(
    pool: PgPool,
) {
    let rig = rig(pool, &[]).await;
    diary(&rig, 2).await;
    rig.llm.on("POST /v1/messages", vec![good()]);
    let run = start(
        &rig,
        json!({"model": SONNET, "effort": "low", "diary": 2, "random": 0}),
    )
    .await;
    assert_eq!(
        (run["planned"].clone(), run["vocab_version"].clone()),
        (json!(2), json!(VOCAB_VERSION))
    );
    let run = finished(&rig, run["id"].as_i64().unwrap()).await;
    assert_eq!(
        (
            run["status"].clone(),
            run["done"].clone(),
            run["failed"].clone()
        ),
        (json!("done"), json!(2), json!(0)),
        "{run}"
    );
    // Sonnet: 1000 входа × 2 $/млн + 200 выхода × 10 $/млн = 0,004 $ за тайтл
    assert!(
        (run["cost"].as_f64().unwrap() - 0.008).abs() < 1e-9,
        "{run}"
    );

    // запрос к модели: словарь одним блоком под точкой кэша, усилие, карточка тайтла
    let req = &rig.requests("/v1/messages")[0];
    let system = req["system"].as_array().unwrap();
    assert_eq!(system.len(), 1);
    assert_eq!(system[0]["cache_control"]["type"], "ephemeral");
    let text = system[0]["text"].as_str().unwrap();
    assert!(
        text.contains("isekai:") && text.contains("fanservice:") && text.contains("unknown=true")
    );
    assert_eq!(req["output_config"]["effort"], "low");
    assert!(
        req["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("Название: Дневник")
    );

    // результат: чужой тег отброшен, источники и уровни сохранены, тайтлы из дневника помечены
    let id = run["id"].as_i64().unwrap();
    let page = rig.get(&format!("/v1/admin/tags/runs/{id}/titles")).await;
    assert_eq!(page.status, StatusCode::OK, "{:?}", page.body);
    assert_eq!(
        (page.body["total"].clone(), page.body["reviewed"].clone()),
        (json!(2), json!(0))
    );
    let item = &page.body["items"][0];
    assert_eq!(item["in_diary"], true);
    assert_eq!(item["vibe"], "Мрачная фантастика про петли времени");
    assert_eq!(item["extra"], json!(["микроволновка"]));
    let tags: Vec<&str> = item["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["tag"].as_str().unwrap())
        .collect();
    assert_eq!(tags.len(), 4, "{tags:?}");
    assert!(!tags.contains(&"made_up_tag"));
    let dark = item["tags"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tag"] == "darkness")
        .unwrap();
    assert_eq!(
        (
            dark["level"].clone(),
            dark["kind"].clone(),
            dark["ru"].clone()
        ),
        (json!(2), json!("level"), json!("Мрачность"))
    );
}

#[sqlx::test]
async fn the_sample_mixes_the_diary_with_popular_visible_titles_and_skips_hidden_ones(
    pool: PgPool,
) {
    let rig = rig(pool, &[]).await;
    diary(&rig, 1).await;
    let popular = catalog_title(&rig, 7001, 90_000).await;
    let hidden = catalog_title(&rig, 7002, 80_000).await;
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(hidden)
        .execute(&rig.app.pool)
        .await
        .unwrap();
    rig.llm.on("POST /v1/messages", vec![good()]);
    // просим 3 случайных, а подходит один: скрытый не берётся, дневниковый не повторяется
    let run = start(&rig, json!({"model": SONNET, "diary": 1, "random": 3})).await;
    assert_eq!(run["planned"], 2);
    let id = run["id"].as_i64().unwrap();
    finished(&rig, id).await;
    let page = rig
        .get(&format!("/v1/admin/tags/runs/{id}/titles?limit=10"))
        .await;
    let items = page.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    // знакомые тайтлы из дневника идут первыми
    assert_eq!(
        (items[0]["in_diary"].clone(), items[1]["in_diary"].clone()),
        (json!(true), json!(false))
    );
    assert_eq!(items[1]["title_id"], popular);
}

#[sqlx::test]
async fn unknown_and_unparsable_answers_are_counted_and_a_run_of_only_failures_is_failed(
    pool: PgPool,
) {
    let rig = rig(pool, &[]).await;
    diary(&rig, 2).await;
    rig.llm.on(
        "POST /v1/messages",
        vec![anthropic(
            r#"{"unknown": true, "tags": [{"tag": "isekai", "confidence": 1}]}"#,
            usage(),
        )],
    );
    let id = start(&rig, json!({"model": SONNET, "diary": 2, "random": 0})).await["id"]
        .as_i64()
        .unwrap();
    finished(&rig, id).await;
    let m = rig.get(&format!("/v1/admin/tags/runs/{id}/metrics")).await;
    assert_eq!(
        (m.body["titles"].clone(), m.body["unknown"].clone()),
        (json!(2), json!(2)),
        "{:?}",
        m.body
    );
    assert!(m.body["avg_tags"].is_null(), "тегов нет — среднего нет");
}

#[sqlx::test]
async fn a_run_of_only_unparsable_answers_is_failed_with_the_errors_kept(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    diary(&rig, 2).await;
    rig.llm.on(
        "POST /v1/messages",
        vec![anthropic("Не знаю такого аниме", usage())],
    );
    let id = start(&rig, json!({"model": SONNET, "diary": 2, "random": 0})).await["id"]
        .as_i64()
        .unwrap();
    let run = finished(&rig, id).await;
    assert_eq!(
        (run["status"].clone(), run["failed"].clone()),
        (json!("failed"), json!(2)),
        "{run}"
    );
    assert!(
        run["error"]
            .as_str()
            .unwrap()
            .contains("every title failed")
    );
    // расход токенов на неудачные ответы всё равно посчитан
    assert!(run["cost"].as_f64().unwrap() > 0.0);
    let page = rig.get(&format!("/v1/admin/tags/runs/{id}/titles")).await;
    assert!(
        page.body["items"][0]["error"]
            .as_str()
            .unwrap()
            .contains("no JSON object")
    );
}

#[sqlx::test]
async fn parameters_and_the_daily_limit_protect_the_bill(pool: PgPool) {
    let rig = rig(pool, &[("TAGS_DAILY_TITLES", "3")]).await;
    diary(&rig, 3).await;
    rig.llm.on("POST /v1/messages", vec![good()]);
    for (body, status) in [
        (
            json!({"model": "nope", "diary": 1, "random": 0}),
            StatusCode::NOT_FOUND,
        ),
        (
            json!({"model": SONNET, "diary": 0, "random": 0}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"model": SONNET, "diary": 400, "random": 0}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"model": SONNET, "effort": "turbo", "diary": 1, "random": 0}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"model": "gemini:g-test", "effort": "low", "diary": 1, "random": 0}),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let r = rig.post("/v1/admin/tags/runs", body.clone()).await;
        assert_eq!(r.status, status, "{body}: {:?}", r.body);
    }
    let first = start(&rig, json!({"model": SONNET, "diary": 2, "random": 0})).await;
    finished(&rig, first["id"].as_i64().unwrap()).await;
    // остаток 1, а просим 2
    let r = rig
        .post(
            "/v1/admin/tags/runs",
            json!({"model": SONNET, "diary": 2, "random": 0}),
        )
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{:?}", r.body);
    assert_eq!(rig.get("/v1/admin/tags").await.body["titles_left_today"], 1);
}

#[sqlx::test]
async fn the_owner_review_counts_untouched_tags_as_right_and_feeds_the_metrics(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    diary(&rig, 2).await;
    rig.llm.on("POST /v1/messages", vec![good()]);
    let id = start(&rig, json!({"model": SONNET, "diary": 2, "random": 0})).await["id"]
        .as_i64()
        .unwrap();
    finished(&rig, id).await;
    let page = rig.get(&format!("/v1/admin/tags/runs/{id}/titles")).await;
    let title = page.body["items"][0]["title_id"].as_i64().unwrap();
    let path = format!("/v1/admin/tags/runs/{id}/titles/{title}/review");

    // чужой тег и чужой тайтл — ошибки
    assert_eq!(
        rig.put(&path, json!({"wrong": ["isekai"]})).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        rig.put(
            &format!("/v1/admin/tags/runs/{id}/titles/999999/review"),
            json!({"wrong": []})
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );

    // у тайтла 4 тега: один неверный, остальные верные; плюс «чего не хватает»
    let saved = rig
        .put(
            &path,
            json!({"wrong": ["mystery"], "missing": "  романтика  "}),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{:?}", saved.body);
    assert_eq!(
        (
            saved.body["reviewed"].clone(),
            saved.body["missing"].clone()
        ),
        (json!(true), json!("романтика"))
    );
    let verdicts: Vec<(String, String)> = saved.body["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["tag"].as_str().unwrap().to_string(),
                t["verdict"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert!(
        verdicts.contains(&("mystery".into(), "wrong".into()))
            && verdicts.contains(&("time_loop".into(), "ok".into())),
        "{verdicts:?}"
    );

    // непроверенные — отдельная выдача
    let rest = rig
        .get(&format!("/v1/admin/tags/runs/{id}/titles?unreviewed=true"))
        .await;
    assert_eq!(rest.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        (rest.body["total"].clone(), rest.body["reviewed"].clone()),
        (json!(2), json!(1))
    );

    let m = rig.get(&format!("/v1/admin/tags/runs/{id}/metrics")).await;
    assert_eq!(
        (
            m.body["reviewed_titles"].clone(),
            m.body["tags_reviewed"].clone()
        ),
        (json!(1), json!(4)),
        "{:?}",
        m.body
    );
    assert!((m.body["precision"].as_f64().unwrap() - 0.75).abs() < 1e-9);
    assert_eq!(
        m.body["precision_by_tag"][0]["tag"], "mystery",
        "самые ошибочные первыми"
    );
    assert_eq!(m.body["missing_notes"][0]["missing"], "романтика");
    // по описанию 3 тега из 4 (mystery по памяти): доля «по памяти» 25 % у каждого тайтла
    assert!((m.body["memory_share"].as_f64().unwrap() - 0.25).abs() < 1e-9);
    assert!((m.body["avg_tags"].as_f64().unwrap() - 4.0).abs() < 1e-9);
    assert!((m.body["cost_per_title"].as_f64().unwrap() - 0.004).abs() < 1e-9);
    // кэш в ответах-заглушках не используется: доля нулевая, а средний расход токенов виден
    assert_eq!(m.body["cache_share"].as_f64(), Some(0.0));
    assert_eq!(
        (
            m.body["avg_input_tokens"].as_f64(),
            m.body["avg_output_tokens"].as_f64()
        ),
        (Some(1000.0), Some(200.0))
    );
    // оценок владельца у тайтлов мало, чтобы предсказание что-то значило
    assert_eq!(m.body["predictability"]["rated_titles"], 2);
    assert!(m.body["predictability"]["tags_corr"].is_null());
}

#[sqlx::test]
async fn two_runs_are_compared_by_flags_and_levels(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    diary(&rig, 2).await;
    rig.llm.on("POST /v1/messages", vec![good()]);
    let a = start(&rig, json!({"model": SONNET, "diary": 2, "random": 0})).await["id"]
        .as_i64()
        .unwrap();
    finished(&rig, a).await;
    // второй прогон тех же тайтлов: тот же ответ — полное совпадение
    let b = start(&rig, json!({"model": SONNET, "diary": 2, "random": 0})).await["id"]
        .as_i64()
        .unwrap();
    finished(&rig, b).await;
    let m = rig
        .get(&format!("/v1/admin/tags/runs/{a}/metrics?compare={b}"))
        .await;
    let ag = &m.body["agreement"];
    assert_eq!(
        (ag["with_run"].clone(), ag["common_titles"].clone()),
        (json!(b), json!(2)),
        "{:?}",
        m.body
    );
    assert_eq!(
        (ag["flags_jaccard"].as_f64(), ag["level_exact"].as_f64()),
        (Some(1.0), Some(1.0))
    );
    assert!(
        rig.get(&format!("/v1/admin/tags/runs/{a}/metrics?compare=999999"))
            .await
            .status
            == StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn a_run_cut_off_by_a_restart_is_marked_failed(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    let id: i64 = sqlx::query_scalar("insert into catalog.tag_runs (model, vocab_version, planned) values ('m', 'v1', 5) returning id")
        .fetch_one(&rig.app.pool)
        .await
        .unwrap();
    assert_eq!(runs::fail_stale(&rig.app.pool).await.unwrap(), 1);
    let r = rig.get(&format!("/v1/admin/tags/runs/{id}")).await;
    assert_eq!(
        (r.body["status"].clone(), r.body["error"].clone()),
        (json!("failed"), json!("the api was restarted"))
    );
}
