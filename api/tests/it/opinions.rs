//! «Мнение маскота»: запуск из админки, одно переписывание по замечаниям, остановка, решение владельца и показ на сайте только одобренного.
//! Поставщик моделей — сервер-заглушка. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::{
    common::{
        self, TOK_ADMIN, TestApp,
        admin_rig::{self, Rig, SONNET, anthropic},
        mock::Reply,
    },
    public_pages::get,
};

use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::TOK_DIARY;
use serde_json::{Value, json};
use sqlx::PgPool;

const IP: &str = "198.51.100.45";
const GOOD: &str = "Дракон под одеялом боится темноты сильнее первоклассника, и на этом месте уже не хочется спорить. Бери, если вечером нужно, чтобы \
никто никого не спасал и все успели поесть! Ждёшь погонь и заговоров? Иди мимо, заскучаешь к третьей чашке чая. А мне нравится, что взрослые тут тоже не знают, что делать!";
const YUKI: &str = "yuki: тихая история о доме, она такое замечает";
const GOOD_EN: &str = "The dragon under the blanket is more scared of the dark than a first grader, and I gave up arguing right there. Take it if you want an \
evening where nobody saves anybody and everyone gets dinner! Waiting for chases and plots? Walk past, you will be bored by the third cup of tea.";

fn reply(text: &str) -> Reply {
    anthropic(
        text,
        json!({"input_tokens": 1000, "output_tokens": 200, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}),
    )
}

fn order(limit: i64, langs: &[&str]) -> Value {
    json!({"model": SONNET, "limit": limit, "langs": langs})
}

async fn start(rig: &Rig, body: Value) -> i64 {
    let r = rig.post("/v1/admin/opinions/runs", body).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["id"].as_i64().unwrap()
}

/// Ждём, пока запуск закончится.
async fn finished(rig: &Rig, id: i64) -> Value {
    for _ in 0..100 {
        let r = rig.get("/v1/admin/opinions/runs").await;
        let runs = r.body.as_array().unwrap().clone();
        let run = runs.into_iter().find(|x| x["id"] == id).unwrap();
        if run["status"] != "running" {
            return run;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("запуск не закончился");
}

async fn texts(rig: &Rig, query: &str) -> Value {
    let r = rig.get(&format!("/v1/admin/opinions/texts?{query}")).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

async fn decide(rig: &Rig, title: i64, lang: &str, text: &str, status: &str) -> common::Resp {
    rig.put(
        &format!("/v1/admin/opinions/texts/{title}/{lang}"),
        json!({"text": text, "status": status}),
    )
    .await
}

#[sqlx::test]
async fn only_an_admin_session_can_spend_money(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("ANTHROPIC_API_KEY", "k")]).await;
    for (method, path) in [
        (Method::GET, "/v1/admin/opinions"),
        (Method::GET, "/v1/admin/opinions/texts?status=draft"),
        (Method::POST, "/v1/admin/opinions/approve"),
    ] {
        let r = app.call(method, path, Some(TOK_ADMIN), None, None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}: {:?}", r.body);
    }
    let body = json!({"items": [{"title_id": 1, "lang": "ru"}], "action": "delete"});
    let r = app
        .call(
            Method::POST,
            "/v1/admin/opinions/bulk",
            Some(TOK_ADMIN),
            None,
            Some(body),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
}

#[sqlx::test]
async fn the_most_popular_title_gets_a_text_that_waits_for_the_owner(pool: PgPool) {
    let rig = admin_rig::rig(pool, &[]).await;
    let top = rig.catalog_title(8001, 900).await;
    rig.catalog_title(8002, 100).await;
    rig.llm
        .on("POST /v1/messages", vec![reply(YUKI), reply(GOOD)]);

    let p = rig
        .get(&format!(
            "/v1/admin/opinions/preview?model={SONNET}&limit=1&langs=ru,en"
        ))
        .await;
    // английского описания нет, значит и текста на английском не будет
    assert_eq!(
        (
            p.body["titles"].as_i64(),
            p.body["texts"].as_i64(),
            p.body["pending_titles"].as_i64()
        ),
        (Some(1), Some(1), Some(2)),
        "{:?}",
        p.body
    );
    assert!(p.body["estimated_cost"].as_f64().unwrap() > 0.0);
    assert!(
        rig.requests("/v1/messages").is_empty(),
        "оценка ничего не тратит"
    );

    let run = finished(&rig, start(&rig, order(1, &["ru"])).await).await;
    assert_eq!(
        (
            run["status"].as_str(),
            run["done"].as_i64(),
            run["failed"].as_i64()
        ),
        (Some("done"), Some(1), Some(0)),
        "{run}"
    );
    assert!(
        (run["cost"].as_f64().unwrap() - 0.008).abs() < 1e-9,
        "{run}"
    );
    let sent = &rig.requests("/v1/messages")[0];
    let card = sent["messages"][0]["content"].as_str().unwrap();
    assert!(
        card.contains("Каталог 8001") && card.contains("\"description\""),
        "{card}"
    );

    let list = texts(&rig, "status=draft").await;
    assert_eq!(list["total"], 1, "{list}");
    let item = &list["items"][0];
    assert_eq!(
        (
            item["title_id"].as_i64(),
            item["text"].as_str(),
            item["notes"].clone()
        ),
        (Some(top), Some(GOOD), json!([])),
        "{item}"
    );

    // черновик не виден никому
    let card = format!("/v1/catalog/titles/{top}");
    assert!(
        rig.app
            .get(&card, TOK_DIARY, 7001)
            .await
            .body
            .get("opinion")
            .is_none()
    );
    let r = decide(&rig, top, "ru", GOOD, "approved").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let shown = rig.app.get(&card, TOK_DIARY, 7001).await;
    assert_eq!(shown.body["opinion"]["text"], GOOD, "{:?}", shown.body);

    // одобренное второй раз не заказываем
    let next = finished(&rig, start(&rig, order(1, &["ru"])).await).await;
    assert_eq!(next["done"], 1);
    assert_eq!(texts(&rig, "status=approved").await["total"], 1);
    let none = rig.post("/v1/admin/opinions/runs", order(5, &["ru"])).await;
    assert_eq!(none.status, StatusCode::CONFLICT, "{:?}", none.body);
}

#[sqlx::test]
async fn a_text_with_remarks_is_rewritten_once_and_what_is_left_is_shown(pool: PgPool) {
    let rig = admin_rig::rig(pool, &[]).await;
    let title = rig.catalog_title(8001, 900).await;
    let (bad, worse) = (
        format!("{GOOD} Серий там 9999."),
        format!("{GOOD} Серий — 9999."),
    );
    rig.llm.on(
        "POST /v1/messages",
        vec![
            reply(YUKI),
            reply(&bad),
            reply(&bad),
            reply(&worse),
            reply(GOOD),
        ],
    );

    finished(&rig, start(&rig, order(1, &["ru"])).await).await;
    let asked = rig.requests("/v1/messages");
    assert_eq!(asked.len(), 3, "выбор маскота, текст и одно переписывание");
    let remark = asked[2]["messages"][2]["content"].to_string();
    assert!(
        remark.contains("число, которого нет в карточке"),
        "{remark}"
    );
    let list = texts(&rig, "status=draft&flagged=true").await;
    assert_eq!(
        list["items"][0]["notes"].as_array().unwrap().len(),
        1,
        "{list}"
    );

    // «одобрить без замечаний» спорный текст не трогает
    let r = rig.post("/v1/admin/opinions/approve", json!({})).await;
    assert_eq!(r.body["approved"], 0, "{:?}", r.body);

    // отклонённый пишем заново, и исправленный со второй попытки чист
    decide(&rig, title, "ru", &bad, "rejected").await;
    finished(&rig, start(&rig, order(1, &["ru"])).await).await;
    let list = texts(&rig, "status=draft&flagged=false").await;
    assert_eq!(list["items"][0]["text"], GOOD, "{list}");
    let r = rig.post("/v1/admin/opinions/approve", json!({})).await;
    assert_eq!(r.body["approved"], 1, "{:?}", r.body);

    // правка владельца проверяется заново, пустая не принимается
    let edited = decide(&rig, title, "ru", &worse, "approved").await;
    assert!(
        !edited.body["notes"].as_array().unwrap().is_empty(),
        "{:?}",
        edited.body
    );
    let empty = decide(&rig, title, "ru", "  ", "approved").await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST, "{:?}", empty.body);
}

#[sqlx::test]
async fn a_dead_provider_stops_the_run_and_a_restart_closes_it(pool: PgPool) {
    let rig = admin_rig::rig(pool, &[]).await;
    for i in 0..30 {
        rig.catalog_title(8100 + i, 100).await;
    }
    rig.llm.on("POST /v1/messages", vec![Reply::status(401)]);
    let run = finished(&rig, start(&rig, order(30, &["ru"])).await).await;
    assert_eq!(run["status"], "failed", "{run}");
    assert!(run["error"].as_str().unwrap().contains("401"), "{run}");
    // в работе могло быть несколько запросов, но до конца списка не дошли
    assert!(run["failed"].as_i64().unwrap() < 30, "{run}");

    // два запуска сразу невозможны; остановка и перезапуск закрывают начатый
    sqlx::query("insert into catalog.opinion_runs (model, planned) values ($1, 5)")
        .bind(SONNET)
        .execute(&rig.app.pool)
        .await
        .unwrap();
    let busy = rig.post("/v1/admin/opinions/runs", order(1, &["ru"])).await;
    assert_eq!(busy.status, StatusCode::CONFLICT, "{:?}", busy.body);
    let id = rig.get("/v1/admin/opinions/runs").await.body[0]["id"].clone();
    let stopped = rig
        .post(&format!("/v1/admin/opinions/runs/{id}/stop"), json!({}))
        .await;
    assert_eq!(stopped.body["status"], "stopped", "{:?}", stopped.body);
    let closed = anime_api::services::opinions::runs::fail_stale(&rig.app.pool)
        .await
        .unwrap();
    assert_eq!(closed, 0);
}

#[sqlx::test]
async fn both_languages_of_the_open_page_show_their_own_text(pool: PgPool) {
    let rig = admin_rig::rig(pool, &[]).await;
    let title = rig.catalog_title(8001, 900).await;
    sqlx::query("insert into catalog.title_texts (title_id, lang, name, description, source) values ($1, 'en', 'English One', repeat('A story. ', 30), 'kitsu')")
        .bind(title)
        .execute(&rig.app.pool)
        .await
        .unwrap();
    rig.llm.on("POST /v1/messages", vec![reply(GOOD_EN)]);
    finished(&rig, start(&rig, order(1, &["en"])).await).await;
    let card = rig.requests("/v1/messages")[0]["messages"][0]["content"].to_string();
    assert!(
        card.contains("English One") && !card.contains("описание"),
        "{card}"
    );
    sqlx::query("insert into catalog.mascot_opinions (title_id, lang, mascot, text, status) select title_id, 'ru', mascot, $1, 'draft' from catalog.mascot_opinions")
        .bind("Русский <b>текст</b> {{.}}")
        .execute(&rig.app.pool)
        .await
        .unwrap();
    sqlx::query("update catalog.mascot_opinions set status = 'approved', mascot = 'aya'")
        .execute(&rig.app.pool)
        .await
        .unwrap();
    for (lang, heading, text) in [
        ("en", "<h2>Aya’s take</h2>", "The dragon under the blanket"),
        ("ru", "<h2>Мнение Аи</h2>", "Русский &lt;b&gt;текст"),
    ] {
        let path = format!("/v1/public/pages/anime/{title}?lang={lang}");
        let (status, _, html) = get(&rig.app, &path, IP).await;
        assert_eq!(status, StatusCode::OK, "{html}");
        assert!(html.contains(heading) && html.contains(text), "{html}");
        assert!(!html.contains("{{"), "{html}");
        let (_, _, json) = get(
            &rig.app,
            &format!("/v1/public/titles/{title}?lang={lang}"),
            IP,
        )
        .await;
        assert!(json.contains("\"opinion\":{\"mascot\":\"aya\""), "{json}");
    }
}

async fn bulk(rig: &Rig, items: &[(i64, &str)], action: &str) -> common::Resp {
    let items: Vec<Value> = items
        .iter()
        .map(|(t, l)| json!({"title_id": t, "lang": l}))
        .collect();
    rig.post(
        "/v1/admin/opinions/bulk",
        json!({"items": items, "action": action}),
    )
    .await
}

#[sqlx::test]
async fn the_mascot_is_cast_once_and_the_owner_can_recast(pool: PgPool) {
    let rig = admin_rig::rig(pool, &[]).await;
    let title = rig.catalog_title(8001, 900).await;
    sqlx::query("insert into catalog.title_texts (title_id, lang, name, description, source) values ($1, 'en', 'English One', repeat('A story. ', 30), 'kitsu')")
        .bind(title)
        .execute(&rig.app.pool)
        .await
        .unwrap();
    rig.llm.on(
        "POST /v1/messages",
        vec![reply(YUKI), reply(GOOD), reply(GOOD_EN)],
    );
    finished(&rig, start(&rig, order(1, &["ru", "en"])).await).await;
    let casting = rig.requests("/v1/messages")[0]["system"].to_string();
    for key in ["aya", "rei", "yuki", "kai"] {
        assert!(casting.contains(key), "{casting}");
    }
    let list = texts(&rig, "status=draft").await;
    assert_eq!(list["total"], 2, "{list}");
    for item in list["items"].as_array().unwrap() {
        assert_eq!(item["mascot"], "yuki", "{item}");
        assert_eq!(
            item["voice"],
            json!({"mascot": "yuki", "reason": "тихая история о доме, она такое замечает", "manual": false}),
            "{item}"
        );
    }

    // владелец отдал тайтл Каю по одному из текстов: оба языка ждут переписывания, выбор больше не спрашиваем
    let r = rig
        .post(
            "/v1/admin/opinions/bulk",
            json!({"items": [{"title_id": title, "lang": "ru"}], "action": "voice", "mascot": "kai"}),
        )
        .await;
    assert_eq!(r.body["changed"], 2, "{:?}", r.body);
    let before = rig.requests("/v1/messages").len();
    finished(&rig, start(&rig, order(1, &["ru"])).await).await;
    let sent = rig.requests("/v1/messages");
    assert!(!sent[before]["system"].to_string().contains("rei ("));
    let list = texts(&rig, "status=draft").await;
    assert_eq!(
        (
            list["items"][0]["mascot"].as_str(),
            list["items"][0]["voice"]["manual"].as_bool()
        ),
        (Some("kai"), Some(true)),
        "{list}"
    );
}

#[sqlx::test]
async fn one_action_changes_every_selected_text(pool: PgPool) {
    let rig = admin_rig::rig(pool, &[]).await;
    let mut ids = Vec::new();
    for i in 0..3 {
        ids.push(rig.catalog_title(8001 + i, 100).await);
    }
    sqlx::query("insert into catalog.mascot_opinions (title_id, lang, mascot, text) select unnest($1::bigint[]), 'ru', 'aya', 'Текст'")
        .bind(&ids)
        .execute(&rig.app.pool)
        .await
        .unwrap();
    let two = [(ids[0], "ru"), (ids[1], "ru")];
    for (action, status) in [
        ("publish", "approved"),
        ("hide", "draft"),
        ("rewrite", "rejected"),
    ] {
        let r = bulk(&rig, &two, action).await;
        assert_eq!(r.body["changed"], 2, "{action}: {:?}", r.body);
        let again = bulk(&rig, &two, action).await;
        assert_eq!(again.body["changed"], 0, "{action}: {:?}", again.body);
        let left = if status == "draft" { 3 } else { 2 };
        assert_eq!(
            texts(&rig, &format!("status={status}")).await["total"],
            left
        );
    }
    let r = bulk(&rig, &two, "delete").await;
    assert_eq!(r.body["changed"], 2, "{:?}", r.body);
    assert_eq!(
        texts(&rig, "status=draft").await["items"][0]["title_id"],
        ids[2]
    );

    // другой язык того же тайтла не задет; пустой список и маскот не к месту — ошибка запроса
    assert_eq!(
        bulk(&rig, &[(ids[2], "en")], "delete").await.body["changed"],
        0
    );
    for r in [
        bulk(&rig, &[], "delete").await,
        bulk(&rig, &two, "voice").await,
    ] {
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    }
}
