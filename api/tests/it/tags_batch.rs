//! Боевая разметка каталога пакетами (R10): пакет уходит поставщику один раз со всеми ещё не размеченными видимыми тайтлами, фоновая задача
//! дожидается его окончания и сохраняет компактные ответы, цена считается с пакетной скидкой, повторный запуск ничего лишнего не отправляет.
//! Поставщик — сервер-заглушка. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use std::time::Duration;

use axum::http::StatusCode;
use common::admin_rig::{Rig, SONNET};
use common::mock::Reply;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn rig(pool: PgPool) -> Rig {
    common::admin_rig::rig(pool, &[("TAGS_BATCH_POLL_SECS", "1")]).await
}

/// Строка результата пакета: успех с ответом модели.
fn line(title: i64, text: &str) -> String {
    json!({"custom_id": format!("t{title}"), "result": {"type": "succeeded", "message": {
        "content": [{"type": "text", "text": text}], "stop_reason": "end_turn",
        "usage": {"input_tokens": 1000, "output_tokens": 200, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}}}})
    .to_string()
}

fn failed_line(title: i64) -> String {
    json!({"custom_id": format!("t{title}"), "result": {"type": "errored", "error": {"type": "error", "error": {"type": "api_error", "message": "boom"}}}})
        .to_string()
}

/// Заглушка поставщика: создание пакета, состояние (сначала идёт, потом закончился) и результаты. Образец «результаты» идёт первым: он длиннее
/// образца «состояние», который тоже входит в его путь.
fn provider(rig: &Rig, results: Vec<String>) {
    rig.llm
        .on(
            "GET /v1/messages/batches/msgbatch_1/results",
            vec![Reply::json(&results.join("\n"))],
        )
        .on(
            "GET /v1/messages/batches/msgbatch_1",
            vec![
                Reply::json(r#"{"id":"msgbatch_1","processing_status":"in_progress"}"#),
                Reply::json(r#"{"id":"msgbatch_1","processing_status":"ended"}"#),
            ],
        )
        .on(
            "POST /v1/messages/batches",
            vec![Reply::json(
                r#"{"id":"msgbatch_1","processing_status":"in_progress"}"#,
            )],
        );
}

async fn finished(rig: &Rig, id: i64) -> Value {
    for _ in 0..200 {
        let r = rig.get(&format!("/v1/admin/tags/runs/{id}")).await;
        if r.body["status"] != "running" {
            return r.body;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("пакетный прогон не закончился");
}

#[sqlx::test]
async fn a_batch_run_sends_every_pending_title_once_and_stores_compact_answers_at_half_price(
    pool: PgPool,
) {
    let rig = rig(pool).await;
    let (a, b, c) = (
        rig.catalog_title(8001, 300).await,
        rig.catalog_title(8002, 200).await,
        rig.catalog_title(8003, 100).await,
    );
    provider(
        &rig,
        vec![
            line(
                a,
                r#"{"unknown": false, "tags": ["isekai", "fanservice:2", "made_up", "pace:9"]}"#,
            ),
            line(b, r#"{"unknown": true, "tags": ["isekai"]}"#),
            failed_line(c),
        ],
    );

    let p = rig
        .get(&format!("/v1/admin/tags/batch/preview?model={SONNET}"))
        .await;
    assert_eq!(p.status, StatusCode::OK, "{:?}", p.body);
    assert_eq!(
        (p.body["titles"].as_i64(), p.body["pending_total"].as_i64()),
        (Some(3), Some(3))
    );
    assert!(p.body["estimated_cost"].as_f64().unwrap() > 0.0);

    let r = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": "low", "limit": null}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(
        (r.body["mode"].as_str(), r.body["planned"].as_i64()),
        (Some("batch"), Some(3))
    );
    // пока пакет идёт, второй запуск не принимается
    let again = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": null, "limit": null}),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{:?}", again.body);

    let run = finished(&rig, r.body["id"].as_i64().unwrap()).await;
    assert_eq!(run["status"], "done", "{run}");
    assert_eq!(
        (run["done"].as_i64(), run["failed"].as_i64()),
        (Some(2), Some(1))
    );
    // два ответа по 1000 входа и 200 выхода у Sonnet (2 и 10 долларов за миллион) с половинной ценой пакета
    assert!(
        (run["cost"].as_f64().unwrap() - 0.004).abs() < 1e-9,
        "{run}"
    );

    // один пакет с тремя запросами: общий кэш на час, компактная системная часть, усилие передано
    let created = rig.requests("POST /v1/messages/batches");
    assert_eq!(created.len(), 1);
    let requests = created[0]["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 3);
    let params = &requests[0]["params"];
    assert_eq!(params["system"][0]["cache_control"]["ttl"], "1h");
    assert_eq!(params["output_config"]["effort"], "low");
    let system = params["system"][0]["text"].as_str().unwrap();
    assert!(system.contains("isekai:") && !system.contains("vibe"));
    // самый популярный тайтл идёт первым
    assert_eq!(requests[0]["custom_id"], format!("t{a}"));

    // теги разобраны строго по словарю, без уверенности и источника; «данных мало» без тегов
    let id = run["id"].as_i64().unwrap();
    let page = rig
        .get(&format!("/v1/admin/tags/runs/{id}/titles?limit=10"))
        .await;
    let item = |t: i64| {
        page.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["title_id"] == t)
            .cloned()
            .unwrap()
    };
    let first = item(a);
    let mut tags: Vec<(&str, Option<i64>)> = first["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["tag"].as_str().unwrap(), t["level"].as_i64()))
        .collect();
    tags.sort();
    assert_eq!(tags, [("fanservice", Some(2)), ("isekai", None)]);
    assert!(first["tags"][0]["confidence"].is_null() && first["tags"][0]["source"].is_null());
    assert!(item(b)["unknown"] == true && item(b)["tags"].as_array().unwrap().is_empty());

    // метрики без уверенности и источника не падают
    let m = rig.get(&format!("/v1/admin/tags/runs/{id}/metrics")).await;
    assert_eq!(m.status, StatusCode::OK, "{:?}", m.body);
    assert!(m.body["memory_share"].is_null());
    // ошибки сгруппированы по причине: тайтл, на который поставщик ответил ошибкой, виден с текстом
    assert_eq!(m.body["error_reasons"][0]["reason"], "boom");
    assert_eq!(m.body["error_reasons"][0]["count"], 1);
    assert!((m.body["avg_tags"].as_f64().unwrap() - 2.0).abs() < 1e-9);
}

#[sqlx::test]
async fn a_failed_title_gets_one_more_try_and_is_then_left_alone(pool: PgPool) {
    let rig = rig(pool).await;
    let a = rig.catalog_title(8101, 300).await;
    let b = rig.catalog_title(8102, 200).await;
    // два пакета подряд: у каждого свои состояние и результаты
    for (n, results) in [
        (
            1,
            vec![
                line(a, r#"{"unknown": false, "tags": ["isekai"]}"#),
                failed_line(b),
            ],
        ),
        (2, vec![failed_line(b)]),
    ] {
        rig.llm
            .on(
                &format!("GET /v1/messages/batches/msgbatch_{n}/results"),
                vec![Reply::json(&results.join("\n"))],
            )
            .on(
                &format!("GET /v1/messages/batches/msgbatch_{n}"),
                vec![Reply::json(&format!(
                    r#"{{"id":"msgbatch_{n}","processing_status":"ended"}}"#
                ))],
            );
    }
    rig.llm.on(
        "POST /v1/messages/batches",
        vec![
            Reply::json(r#"{"id":"msgbatch_1","processing_status":"in_progress"}"#),
            Reply::json(r#"{"id":"msgbatch_2","processing_status":"in_progress"}"#),
        ],
    );
    let first = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": null, "limit": null}),
        )
        .await;
    finished(&rig, first.body["id"].as_i64().unwrap()).await;

    // размечен только первый: второй завершился ошибкой и вернётся в выборку; потолок limit работает
    let p = rig
        .get(&format!(
            "/v1/admin/tags/batch/preview?model={SONNET}&limit=5"
        ))
        .await;
    assert_eq!(
        (p.body["titles"].as_i64(), p.body["pending_total"].as_i64()),
        (Some(1), Some(1))
    );

    // вторая попытка снова неудачна; третьей не будет: сбой, который повторяется, повтором не лечится, а попытка стоит денег
    let second = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": null, "limit": null}),
        )
        .await;
    assert_eq!(second.body["planned"], 1, "{:?}", second.body);
    finished(&rig, second.body["id"].as_i64().unwrap()).await;
    let none = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": null, "limit": null}),
        )
        .await;
    assert_eq!(none.status, StatusCode::CONFLICT, "{:?}", none.body);
    // предпросмотр прямо говорит, сколько тайтлов выпало из выборки после двух неудач
    let p = rig
        .get(&format!("/v1/admin/tags/batch/preview?model={SONNET}"))
        .await;
    assert_eq!(
        (p.body["titles"].as_i64(), p.body["given_up"].as_i64()),
        (Some(0), Some(1)),
        "{:?}",
        p.body
    );

    let wrong = rig.get("/v1/admin/tags/batch/preview?model=nope").await;
    assert_eq!(wrong.status, StatusCode::NOT_FOUND, "{:?}", wrong.body);
    let bad = rig
        .get(&format!(
            "/v1/admin/tags/batch/preview?model={SONNET}&limit=0"
        ))
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
}

#[sqlx::test]
async fn an_empty_catalog_has_nothing_to_tag(pool: PgPool) {
    let rig = rig(pool).await;
    let none = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": null, "limit": null}),
        )
        .await;
    assert_eq!(none.status, StatusCode::CONFLICT, "{:?}", none.body);
}

/// Строка ответа порции: номер тайтла и теги.
fn portion_line(id: i64, tags: &str) -> String {
    format!(r#"{{"id": {id}, "unknown": false, "tags": {tags}}}"#)
}

/// Поставщик без пакетов (Gemini в стенде, так же DeepSeek) размечает порциями: все карточки в одном запросе, ответ строкой на тайтл, усилие игнорируется,
/// цена полная и делится между тайтлами порции; тайтл без строки в ответе получает временную ошибку и добирается следующим запуском.
#[sqlx::test]
async fn a_provider_without_batches_tags_a_portion_in_one_request_at_full_price(pool: PgPool) {
    let rig =
        common::admin_rig::rig(pool, &[("GEMINI_PRICE_IN", "1"), ("GEMINI_PRICE_OUT", "4")]).await;
    let a = rig.catalog_title(8201, 300).await;
    let b = rig.catalog_title(8202, 200).await;
    let c = rig.catalog_title(8203, 100).await;
    rig.llm.on(
        "generateContent",
        vec![
            // в ответе нет строки для c, у b тег чужой словарю: его отбросит разбор, но тайтл сохранится
            common::admin_rig::gemini(&format!(
                "```json\n{}\n{}\n```",
                portion_line(a, r#"["level_system", "monster_hunting"]"#),
                portion_line(b, r#"["journey", "no_such_tag"]"#)
            )),
            common::admin_rig::gemini(&portion_line(c, r#"["journey"]"#)),
        ],
    );
    let run = |effort: Value| {
        rig.post(
            "/v1/admin/tags/batch",
            json!({"model": common::admin_rig::GEMINI, "effort": effort, "limit": null, "vocab_version": "v3"}),
        )
    };
    let r = run(json!("low")).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert!(
        r.body["effort"].is_null(),
        "усилие у Gemini не хранится: {:?}",
        r.body
    );
    let done = finished(&rig, r.body["id"].as_i64().unwrap()).await;
    assert_eq!(
        (
            done["status"].clone(),
            done["done"].clone(),
            done["failed"].clone()
        ),
        (json!("done"), json!(2), json!(1)),
        "{done}"
    );
    assert_eq!(
        rig.requests("generateContent").len(),
        1,
        "три тайтла — один запрос"
    );
    // карточки порции и формат ответа в запросе
    let sent = rig.requests("generateContent")[0].to_string();
    assert!(
        sent.contains(&format!("### {a}"))
            && sent.contains(&format!("### {c}"))
            && sent.contains("ФОРМАТ ПОРЦИИ")
    );
    // 200 входных и 50 выходных токенов заглушки на порцию: 200·1 + 50·4 = 400 микродолларов, без скидки пакета
    assert!(
        (done["cost"].as_f64().unwrap() - 0.0004).abs() < 1e-9,
        "{done}"
    );
    let tagged: i64 = sqlx::query_scalar(
        "select count(distinct title_id) from catalog.current_title_tags where vocab_version = 'v3' and tag in ('level_system', 'monster_hunting', 'journey')",
    )
    .fetch_one(&rig.app.pool)
    .await
    .unwrap();
    assert_eq!(tagged, 2);
    // повтор: размеченные не уходят, c получает ответ
    let again = run(json!(null)).await;
    assert_eq!(again.status, StatusCode::CREATED, "{:?}", again.body);
    assert_eq!(again.body["planned"], 1);
    let done = finished(&rig, again.body["id"].as_i64().unwrap()).await;
    assert_eq!(
        (done["status"].clone(), done["done"].clone()),
        (json!("done"), json!(1)),
        "{done}"
    );
    // неизвестное усилие у модели с усилием — ошибка, у модели без усилия не проверяется
    let bad = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": "turbo", "limit": null}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
}

/// Порции режутся по `TAGS_LIVE_GROUP`: при размере 2 пять тайтлов — три запроса.
#[sqlx::test]
async fn portions_are_cut_by_the_configured_group_size(pool: PgPool) {
    let rig = common::admin_rig::rig(pool, &[("TAGS_LIVE_GROUP", "2")]).await;
    let mut ids = Vec::new();
    for n in 0..5 {
        ids.push(rig.catalog_title(8400 + n, 500 - n as i32).await);
    }
    rig.llm.on(
        "generateContent",
        vec![common::admin_rig::gemini("нет ответа")],
    );
    let r = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": common::admin_rig::GEMINI, "effort": null, "limit": null}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    finished(&rig, r.body["id"].as_i64().unwrap()).await;
    assert_eq!(rig.requests("generateContent").len(), 3);
}

/// Ошибки перегрузки, записанные до метки `transient:`, миграция 0049 помечает задним числом, и тайтл не выпадает из выборки после двух таких сбоев.
#[sqlx::test]
async fn legacy_overload_errors_are_relabelled_and_do_not_count_as_attempts(pool: PgPool) {
    let rig = common::admin_rig::rig(pool, &[]).await;
    let id = rig.catalog_title(8501, 300).await;
    for n in 0..2 {
        let run: i64 = sqlx::query_scalar(
            "insert into catalog.tag_runs (model, vocab_version, mode, planned, status) values ('deepseek:m', 'v2', 'batch', 1, 'done') returning id",
        )
        .fetch_one(&rig.app.pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into catalog.tag_run_titles (run_id, title_id, error) values ($1, $2, $3)",
        )
        .bind(run)
        .bind(id)
        .bind(if n == 0 {
            "deepseek answered 429: <html>"
        } else {
            "deepseek answered 503: {}"
        })
        .execute(&rig.app.pool)
        .await
        .unwrap();
    }
    let url = format!("/v1/admin/tags/batch/preview?model={SONNET}");
    let preview = || rig.get(&url);
    assert_eq!(
        preview().await.body["given_up"],
        1,
        "до миграции два сбоя вычёркивают тайтл"
    );
    sqlx::raw_sql(include_str!(
        "../../migrations/0049_tag_errors_transient.sql"
    ))
    .execute(&rig.app.pool)
    .await
    .unwrap();
    let p = preview().await;
    assert_eq!(
        (p.body["titles"].clone(), p.body["given_up"].clone()),
        (json!(1), json!(0)),
        "{:?}",
        p.body
    );
}

/// Перегрузка поставщика не должна навсегда вычёркивать тайтл: временные сбои помечаются и не считаются попытками, а настоящие (не разобранный ответ) считаются.
#[sqlx::test]
async fn overload_failures_do_not_use_up_the_attempts_of_a_title(pool: PgPool) {
    let rig = common::admin_rig::rig(pool, &[]).await;
    rig.catalog_title(8301, 300).await;
    rig.llm.on("generateContent", vec![Reply::status(503)]);
    for round in 1..=4 {
        let r = rig
            .post(
                "/v1/admin/tags/batch",
                json!({"model": common::admin_rig::GEMINI, "effort": null, "limit": null}),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "раунд {round}: {:?}", r.body);
        let done = finished(&rig, r.body["id"].as_i64().unwrap()).await;
        assert_eq!(done["status"], "failed", "{done}");
    }
    let marked: i64 = sqlx::query_scalar(
        "select count(*) from catalog.tag_run_titles where error like 'transient:%'",
    )
    .fetch_one(&rig.app.pool)
    .await
    .unwrap();
    assert_eq!(marked, 4);
}

#[sqlx::test]
async fn a_v3_sample_run_uses_the_v3_prompt_and_keeps_the_v2_tags_of_the_same_titles(pool: PgPool) {
    let rig = rig(pool).await;
    let diary = rig.seed_diary(8101, "D", "Д", 9).await;
    let other = rig.catalog_title(8102, 100).await;
    common::tags::tagged(&rig.app, diary, "batch", &[("isekai", None)]).await;

    for bad in [
        json!({"model": SONNET, "effort": null, "limit": null, "vocab_version": "v9", "sample_heads": null}),
        json!({"model": SONNET, "effort": null, "limit": null, "vocab_version": "v3", "sample_heads": 0}),
    ] {
        let r = rig.post("/v1/admin/tags/batch", bad).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    }

    provider(
        &rig,
        vec![
            line(
                diary,
                r#"{"unknown": false, "tags": ["level_system", "fanservice", "pace:1", "urban_fantasy"]}"#,
            ),
            line(other, r#"{"unknown": false, "tags": ["monster_hunting"]}"#),
        ],
    );
    let p = rig
        .get(&format!(
            "/v1/admin/tags/batch/preview?model={SONNET}&vocab_version=v3&sample_heads=5"
        ))
        .await;
    assert_eq!(p.body["titles"], 2, "{:?}", p.body);
    let r = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": "low", "limit": null, "vocab_version": "v3", "sample_heads": 5}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let run = finished(&rig, r.body["id"].as_i64().unwrap()).await;
    assert_eq!(run["status"], "done", "{run}");
    assert_eq!(run["vocab_version"], "v3");

    // системная часть — словарь v3: флаги без уровней
    let created = rig.requests("POST /v1/messages/batches");
    let system = created[0]["requests"][0]["params"]["system"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        system.contains("level_system:")
            && system.contains("monster_hunting:")
            && !system.contains("pace:")
    );

    // разбор по словарю v3: чужой ключ (urban_fantasy из v2) и уровень отброшены, fanservice — флаг
    let tags: Vec<(String, String, Option<i16>)> = sqlx::query_as(
        "select c.vocab_version, c.tag, c.level from catalog.current_title_tags c where c.title_id = $1 order by 1, 2",
    )
    .bind(diary)
    .fetch_all(&rig.app.pool)
    .await
    .unwrap();
    assert_eq!(
        tags,
        [
            ("v2".to_string(), "isekai".to_string(), None),
            ("v3".to_string(), "fanservice".to_string(), None),
            ("v3".to_string(), "level_system".to_string(), None),
        ],
        "прогон v3 не должен прятать теги v2"
    );

    // уже размеченное в v3 повторно не уходит
    let again = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": null, "limit": null, "vocab_version": "v3", "sample_heads": 5}),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{:?}", again.body);
}

#[sqlx::test]
async fn a_manga_run_takes_only_manga_and_reads_the_manga_rules(pool: PgPool) {
    let rig = rig(pool).await;
    let anime = rig.catalog_title(8201, 100).await;
    let manga = rig.catalog_title(8202, 200).await;
    let hidden = rig.catalog_title(8203, 300).await;
    sqlx::query("update catalog.titles set media_type = 'manga', kind = 'manhwa', episodes_total = null, chapters_total = 652, is_adult = (id = $2) where id = any($1)")
        .bind(vec![manga, hidden])
        .bind(hidden)
        .execute(&rig.app.pool)
        .await
        .unwrap();
    provider(
        &rig,
        vec![line(
            manga,
            r#"{"unknown": false, "tags": ["weak_to_strong", "darkness:2"]}"#,
        )],
    );
    let r = rig
        .post(
            "/v1/admin/tags/batch",
            json!({"model": SONNET, "effort": "low", "limit": null, "media": "manga"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["planned"], 1, "ни аниме, ни скрытая манга не уходят");
    let run = finished(&rig, r.body["id"].as_i64().unwrap()).await;
    assert_eq!(run["done"], 1, "{run}");

    let created = rig.requests("POST /v1/messages/batches");
    let sent = created[0]["requests"].as_array().unwrap();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["custom_id"], format!("t{manga}"));
    assert!(
        sent[0]["params"]["system"][0]["text"]
            .as_str()
            .unwrap()
            .contains("манхву")
    );
    assert!(sent[0].to_string().contains("Глав: 652"));

    // аниме по-прежнему ждёт своей разметки
    let p = rig
        .get(&format!("/v1/admin/tags/batch/preview?model={SONNET}"))
        .await;
    assert_eq!(p.body["titles"], 1, "{:?}", p.body);
    let _ = anime;
}
