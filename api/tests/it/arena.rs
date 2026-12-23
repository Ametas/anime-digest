//! Арена моделей через HTTP под настоящей админской сессией: слепота до оценки, контекст из дневника, кэш-точка, история каждой стороны,
//! сбой одной модели, лимиты, оценка и сводка. Поставщики заменены сервером-заглушкой; Telegram тоже.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::arena;
use axum::http::{Method, StatusCode};
use common::admin_rig::{self, ADMIN_TG, GEMINI, Rig, SONNET, anthropic, gemini};
use common::admin_session::*;
use common::mock::Reply;
use common::{TOK_ADMIN, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Стенд: админская сессия, заглушки поставщиков и владелец с одним просмотренным аниме (общая часть — `common::admin_rig`).
async fn rig(pool: PgPool, extra: &[(&str, &str)]) -> Rig {
    let rig = admin_rig::rig(pool, extra).await;
    rig.seed_diary(5001, "Steins;Gate", "Врата Штейна", 10)
        .await;
    rig
}

impl Rig {
    async fn put_setting(&self, body: Value) -> common::Resp {
        self.put("/v1/admin/arena/settings", body).await
    }
    fn script(&self, anthropic_replies: Vec<Reply>, gemini_replies: Vec<Reply>) {
        self.llm.on("POST /v1/messages", anthropic_replies);
        self.llm.on("generateContent", gemini_replies);
    }
    async fn start(&self, text: &str) -> Value {
        let r = self
            .post("/v1/admin/arena/battles", json!({"text": text}))
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        r.body
    }
}

const USAGE: fn() -> Value = || json!({"input_tokens": 1000, "output_tokens": 500, "cache_read_input_tokens": 3000, "cache_creation_input_tokens": 0});

#[sqlx::test]
async fn the_arena_is_admin_session_only_and_needs_two_models(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("ANTHROPIC_API_KEY", "k")]).await;
    // служебный токен админа сессии не имеет: у него нет дневника
    let r = app
        .call(Method::GET, "/v1/admin/arena", Some(TOK_ADMIN), None, None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let r = app
        .call(Method::GET, "/v1/admin/arena", None, None, None)
        .await;
    assert!(matches!(
        r.status,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
    ));
}

#[sqlx::test]
async fn without_models_the_arena_is_not_ready(pool: PgPool) {
    let (app, _tg) = app_with_telegram_and(pool, "creator", &[]).await;
    let cookie = {
        let site = app.site_sign_in(ADMIN_TG).await;
        app.elevate(&site).await
    };
    let r = app
        .session_call(Method::GET, "/v1/admin/arena", Some(&cookie), &[], None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (r.body["ready"].clone(), r.body["models"].clone()),
        (json!(false), json!(0))
    );
    let r = app
        .send(
            "/v1/admin/arena/battles",
            &cookie,
            Some(json!({"text": "что посмотреть"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

/// Одна модель (например, только DeepSeek): диалог одиночный — отвечает одна сторона, модель и расходы видны сразу, оценка «хорошо» или «плохо»,
/// а оценки сравнения к нему не подходят; в сводке одиночные «хорошо» и «плохо» считаются отдельно от побед.
#[sqlx::test]
async fn with_one_model_the_arena_runs_solo_and_is_rated_good_or_bad(pool: PgPool) {
    let rig = rig(pool, &[("GEMINI_API_KEY", "")]).await;
    let status = rig.get("/v1/admin/arena").await;
    assert_eq!(
        (
            status.body["ready"].clone(),
            status.body["solo"].clone(),
            status.body["models"].clone()
        ),
        (json!(true), json!(true), json!(1)),
        "{:?}",
        status.body
    );
    rig.llm.on(
        "POST /v1/messages",
        vec![anthropic("ответ Claude", USAGE())],
    );
    let b = rig.start("посоветуй что-то вроде Врат Штейна").await;
    let id = b["id"].as_i64().unwrap();
    assert_eq!(b["solo"], true, "{b}");
    let turn = &b["turns"][0];
    assert_eq!(turn["a"]["text"], "ответ Claude", "{turn}");
    assert!(
        turn["b"]["text"].is_null() && turn["b"]["error"].is_null(),
        "{turn}"
    );
    assert_eq!(
        b["reveal"]["model_a"], SONNET,
        "сравнивать не с чем: модель видна сразу"
    );
    assert!(b["reveal"]["model_b"].is_null());
    assert!(turn["cost_a"]["usage"].is_object(), "{turn}");
    assert_eq!(b["can_continue"], true);

    let url = format!("/v1/admin/arena/battles/{id}/vote");
    let wrong = rig.post(&url, json!({"vote": "a"})).await;
    assert_eq!(wrong.status, StatusCode::BAD_REQUEST, "{:?}", wrong.body);
    let r = rig.post(&url, json!({"vote": "good"})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["vote"], "good");
    assert_eq!(r.body["can_continue"], false);

    let list = rig.get("/v1/admin/arena/battles").await;
    assert_eq!(list.body["items"][0]["model_a"], SONNET, "{:?}", list.body);
    let stats = rig.get("/v1/admin/arena/stats").await;
    let row = &stats.body["models"][0];
    assert_eq!(
        (
            row["model"].clone(),
            row["battles"].clone(),
            row["good"].clone(),
            row["wins"].clone()
        ),
        (json!(SONNET), json!(1), json!(1), json!(0)),
        "{row}"
    );
}

#[sqlx::test]
async fn a_battle_is_blind_carries_the_diary_context_and_marks_the_cache_point(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.script(
        vec![anthropic("ответ Claude", USAGE())],
        vec![gemini("ответ Gemini")],
    );
    let b = rig.start("посоветуй что-то вроде Врат Штейна").await;

    // слепота: оба ответа есть, названий моделей и расходов нет
    assert_eq!(
        b["turns"][0]["prompt"],
        "посоветуй что-то вроде Врат Штейна"
    );
    let texts = [
        b["turns"][0]["a"]["text"].as_str().unwrap(),
        b["turns"][0]["b"]["text"].as_str().unwrap(),
    ];
    assert!(
        texts.contains(&"ответ Claude") && texts.contains(&"ответ Gemini"),
        "{texts:?}"
    );
    assert!(b["reveal"].is_null() && b["turns"][0]["cost_a"].is_null() && b["vote"].is_null());
    assert_eq!(b["can_continue"], true);

    // запрос Anthropic: ключ, версия, кэш-точка на последнем блоке системной части, профиль владельца, без параметров выборки
    let seen = rig.llm.seen();
    let a = seen.iter().find(|s| s.path == "/v1/messages").unwrap();
    let header = |name: &str| {
        a.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(header("x-api-key"), Some("sk-test-anthropic"));
    assert_eq!(header("anthropic-version"), Some("2023-06-01"));
    let body: Value = serde_json::from_str(&a.body).unwrap();
    assert_eq!(body["model"], SONNET);
    let system = body["system"].as_array().unwrap();
    assert_eq!(
        system.len(),
        4,
        "образ, общие правила, профиль, напоминание о роли"
    );
    assert!(system[0].get("cache_control").is_none() && system[1].get("cache_control").is_none());
    assert_eq!(system[3]["cache_control"]["type"], "ephemeral");
    assert!(
        system[0]["text"].as_str().unwrap().starts_with("Ты — Ая"),
        "образ маскота дня по умолчанию (Ая) в первом блоке"
    );
    assert!(
        system[1]["text"]
            .as_str()
            .unwrap()
            .starts_with("Правила, которые важнее образа")
    );
    let profile = system[2]["text"].as_str().unwrap();
    assert!(
        profile.contains("Врата Штейна")
            && profile.contains("оценка 10/10")
            && profile.contains("просмотрено"),
        "{profile}"
    );
    for key in ["temperature", "top_p", "top_k"] {
        assert!(body.get(key).is_none());
    }
    // запрос Gemini: ключ в заголовке, системная часть теми же блоками
    let g = seen
        .iter()
        .find(|s| s.path.contains("generateContent"))
        .unwrap();
    assert!(
        g.headers
            .iter()
            .any(|(k, v)| k == "x-goog-api-key" && v == "g-test-key")
    );
    let gbody: Value = serde_json::from_str(&g.body).unwrap();
    assert_eq!(
        gbody["systemInstruction"]["parts"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

/// Характер маскота выбирается для диалога: его образ — первый блок системной части, версия промпта диалога — версия образа (сводка считает
/// образы отдельно); список образов отдаёт состояние арены, неизвестный образ — 400.
#[sqlx::test]
async fn the_mascot_persona_is_chosen_per_battle_and_counted_apart(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    let status = rig.get("/v1/admin/arena").await;
    assert_eq!(
        status.body["personas"],
        json!(["aya", "rei", "yuki", "kai"])
    );
    rig.script(
        vec![anthropic("ответ Claude", USAGE())],
        vec![gemini("ответ Gemini")],
    );
    let r = rig
        .post(
            "/v1/admin/arena/battles",
            json!({"text": "что посмотреть", "persona": "rei"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["id"].as_i64().unwrap();
    let seen = rig.llm.seen();
    let body: Value =
        serde_json::from_str(&seen.iter().find(|s| s.path == "/v1/messages").unwrap().body)
            .unwrap();
    assert!(
        body["system"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with(&anime_mascots::Mascot::Rei.character().prompt()),
        "{}",
        body["system"][0]
    );
    rig.post(
        &format!("/v1/admin/arena/battles/{id}/vote"),
        json!({"vote": "tie"}),
    )
    .await;
    let stats = rig.get("/v1/admin/arena/stats").await;
    assert!(
        stats.body["models"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["prompt_version"] == "v9-rei"),
        "{:?}",
        stats.body
    );
    let bad = rig
        .post(
            "/v1/admin/arena/battles",
            json!({"text": "что посмотреть", "persona": "pirate"}),
        )
        .await;
    assert!(
        bad.status == StatusCode::BAD_REQUEST || bad.status == StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        bad.body
    );
}

#[sqlx::test]
async fn voting_reveals_the_models_with_costs_and_closes_the_battle(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.script(
        vec![anthropic("ответ Claude", USAGE())],
        vec![gemini("ответ Gemini")],
    );
    let b = rig.start("ещё что-нибудь").await;
    let id = b["id"].as_i64().unwrap();

    let bad = rig
        .post(
            &format!("/v1/admin/arena/battles/{id}/vote"),
            json!({"vote": "лучше"}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);

    let r = rig
        .post(
            &format!("/v1/admin/arena/battles/{id}/vote"),
            json!({"vote": "a"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let (ma, mb) = (
        r.body["reveal"]["model_a"].as_str().unwrap(),
        r.body["reveal"]["model_b"].as_str().unwrap(),
    );
    assert_eq!(
        {
            let mut v = [ma, mb];
            v.sort();
            v
        },
        [SONNET, GEMINI]
    );
    // расходы раскрыты: у Sonnet (2/10/0,10 за млн) 1000 входа + 500 выхода + 3000 из кэша = 0,0073 $; у Gemini цены в конфиге нет
    let (claude_side, gemini_side) = if ma == SONNET {
        ("cost_a", "cost_b")
    } else {
        ("cost_b", "cost_a")
    };
    let turn = &r.body["turns"][0];
    assert!(
        (turn[claude_side]["cost"].as_f64().unwrap() - 0.0073).abs() < 1e-9,
        "{turn}"
    );
    assert_eq!(turn[claude_side]["usage"]["cache_read"], 3000);
    assert!(turn[gemini_side]["cost"].is_null());
    assert_eq!(turn[gemini_side]["usage"]["input"], 200);

    // оценённый диалог закрыт: ни второй оценки, ни нового хода
    let again = rig
        .post(
            &format!("/v1/admin/arena/battles/{id}/vote"),
            json!({"vote": "b"}),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    let more = rig
        .post(
            &format!("/v1/admin/arena/battles/{id}/turns"),
            json!({"text": "ещё"}),
        )
        .await;
    assert_eq!(more.status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn each_side_continues_its_own_conversation(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.script(
        vec![
            anthropic("Claude 1", USAGE()),
            anthropic("Claude 2", USAGE()),
        ],
        vec![gemini("Gemini 1"), gemini("Gemini 2")],
    );
    let b = rig.start("первый запрос").await;
    let id = b["id"].as_i64().unwrap();
    let r = rig
        .post(
            &format!("/v1/admin/arena/battles/{id}/turns"),
            json!({"text": "а помрачнее"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["turns"].as_array().unwrap().len(), 2);

    let claude = rig.requests("/v1/messages");
    let second = &claude[1]["messages"];
    assert_eq!(second.as_array().unwrap().len(), 3);
    assert_eq!(
        (
            second[0]["content"].clone(),
            second[1]["content"].clone(),
            second[2]["content"].clone()
        ),
        (
            json!("первый запрос"),
            json!("Claude 1"),
            json!("а помрачнее")
        )
    );
    // системная часть та же, поэтому кэш поставщика переиспользуется
    assert_eq!(claude[0]["system"], claude[1]["system"]);
    let gem = rig.requests("generateContent");
    assert_eq!(gem[1]["contents"][1]["role"], "model");
    assert_eq!(gem[1]["contents"][1]["parts"][0]["text"], "Gemini 1");
}

#[sqlx::test]
async fn a_failing_model_does_not_cancel_the_turn_and_its_side_cannot_continue(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.script(
        vec![
            anthropic("Claude 1", USAGE()),
            anthropic("Claude 2", USAGE()),
        ],
        vec![Reply::status(500)],
    );
    let b = rig.start("запрос").await;
    let id = b["id"].as_i64().unwrap();
    let t = &b["turns"][0];
    let sides = [&t["a"], &t["b"]];
    let failed = sides
        .iter()
        .filter(|s| s["text"].is_null() && s["error"].as_str().unwrap().contains("500"))
        .count();
    let fine = sides.iter().filter(|s| s["text"] == "Claude 1").count();
    assert_eq!((failed, fine), (1, 1), "{t}");

    let r = rig
        .post(
            &format!("/v1/admin/arena/battles/{id}/turns"),
            json!({"text": "дальше"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let t2 = &r.body["turns"][1];
    let errors: Vec<&str> = [&t2["a"], &t2["b"]]
        .iter()
        .filter_map(|s| s["error"].as_str())
        .collect();
    assert_eq!(errors.len(), 1, "{t2}");
    assert!(
        errors[0].contains("продолжить её диалог нельзя"),
        "{errors:?}"
    );
}

#[sqlx::test]
async fn the_daily_budget_and_the_turn_cap_protect_the_bill(pool: PgPool) {
    let rig = rig(pool, &[("ARENA_DAILY_TURNS", "3")]).await;
    rig.script(vec![anthropic("Claude", USAGE())], vec![gemini("Gemini")]);
    let b = rig.start("один").await;
    let id = b["id"].as_i64().unwrap();
    let path = format!("/v1/admin/arena/battles/{id}/turns");
    assert_eq!(
        rig.post(&path, json!({"text": "два"})).await.status,
        StatusCode::OK
    );
    assert_eq!(
        rig.post(&path, json!({"text": "три"})).await.status,
        StatusCode::OK
    );
    let r = rig.post(&path, json!({"text": "четыре"})).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{:?}", r.body);
    let status = rig.get("/v1/admin/arena").await;
    assert_eq!(status.body["turns_left_today"], 0);
    assert_eq!(status.body["max_turns_per_battle"], arena::MAX_TURNS);
}

#[sqlx::test]
async fn a_battle_has_at_most_max_turns(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.script(vec![anthropic("Claude", USAGE())], vec![gemini("Gemini")]);
    let b = rig.start("раз").await;
    let id = b["id"].as_i64().unwrap();
    let path = format!("/v1/admin/arena/battles/{id}/turns");
    for n in 2..=arena::MAX_TURNS {
        assert_eq!(
            rig.post(&path, json!({"text": format!("ход {n}")}))
                .await
                .status,
            StatusCode::OK
        );
    }
    let r = rig.post(&path, json!({"text": "лишний"})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let view = rig.get(&format!("/v1/admin/arena/battles/{id}")).await;
    assert_eq!(view.body["can_continue"], false);
}

#[sqlx::test]
async fn text_is_validated(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    for text in ["", "   ", &"я".repeat(4001)] {
        let r = rig
            .post("/v1/admin/arena/battles", json!({"text": text}))
            .await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "{} знаков",
            text.chars().count()
        );
    }
    assert!(
        rig.llm.seen().is_empty(),
        "до моделей плохой запрос не доходит"
    );
}

#[sqlx::test]
async fn the_list_hides_models_until_the_vote_and_stats_count_only_rated_battles(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.script(vec![anthropic("Claude", USAGE())], vec![gemini("Gemini")]);
    let first = rig.start("первый").await["id"].as_i64().unwrap();
    let second = rig.start("второй").await["id"].as_i64().unwrap();

    let list = rig.get("/v1/admin/arena/battles").await;
    let items = list.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert!(
        items
            .iter()
            .all(|i| i["model_a"].is_null() && i["vote"].is_null()),
        "{items:?}"
    );
    // сводка до оценок пуста: иначе по расходам можно угадать модель в идущем диалоге
    assert_eq!(
        rig.get("/v1/admin/arena/stats").await.body["models"],
        json!([])
    );

    // в первом диалоге выигрывает Sonnet, во втором — Gemini (сторону узнаём по раскрытию)
    for (id, winner) in [(first, SONNET), (second, GEMINI)] {
        let view = rig.get(&format!("/v1/admin/arena/battles/{id}")).await;
        assert!(view.body["reveal"].is_null());
        // раскрываем моделью, а не догадкой: читаем из БД сторону победителя
        let model_a: String = sqlx::query_scalar("select model_a from arena.battles where id = $1")
            .bind(id)
            .fetch_one(&rig.app.pool)
            .await
            .unwrap();
        let vote = if model_a == winner { "a" } else { "b" };
        let r = rig
            .post(
                &format!("/v1/admin/arena/battles/{id}/vote"),
                json!({"vote": vote}),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK);
    }
    let stats = rig.get("/v1/admin/arena/stats").await;
    let models = stats.body["models"].as_array().unwrap();
    let row = |m: &str| models.iter().find(|r| r["model"] == m).unwrap().clone();
    for m in [SONNET, GEMINI] {
        let r = row(m);
        assert_eq!(
            (r["battles"].clone(), r["wins"].clone(), r["losses"].clone()),
            (json!(2), json!(1), json!(1)),
            "{r}"
        );
    }
    let sonnet = row(SONNET);
    assert_eq!(
        sonnet["prompt_version"],
        anime_mascots::chat::version(anime_mascots::Mascot::default())
    );
    assert!((sonnet["avg_cost"].as_f64().unwrap() - 0.0073).abs() < 1e-9);
    // 3000 из 4000 входных токенов прочитаны из кэша
    assert!((sonnet["cache_share"].as_f64().unwrap() - 0.75).abs() < 1e-9);
    assert!(row(GEMINI)["avg_cost"].is_null());
}

#[sqlx::test]
async fn another_owners_battle_is_not_found(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.script(vec![anthropic("Claude", USAGE())], vec![gemini("Gemini")]);
    let id = rig.start("запрос").await["id"].as_i64().unwrap();
    let stranger = rig.owner + 1000;
    assert!(matches!(
        arena::get(&rig.app.pool, stranger, id).await,
        Err(anime_api::error::ApiError::NotFound(_))
    ));
    assert!(matches!(
        arena::vote(&rig.app.pool, stranger, id, "a").await,
        Err(anime_api::error::ApiError::NotFound(_))
    ));
}

#[sqlx::test]
async fn effort_is_a_setting_per_model_fixed_per_battle_and_shown_after_the_vote(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.script(vec![anthropic("Claude", USAGE())], vec![gemini("Gemini")]);

    // список: у Claude есть усилие, у Gemini нет; по умолчанию не задано
    let s = rig.get("/v1/admin/arena/settings").await;
    assert_eq!(s.status, StatusCode::OK, "{:?}", s.body);
    let row = |m: &str| {
        s.body["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["model"] == m)
            .unwrap()
            .clone()
    };
    assert_eq!(
        (
            row(SONNET)["supports_effort"].clone(),
            row(SONNET)["effort"].clone()
        ),
        (json!(true), json!(null))
    );
    assert_eq!(row(GEMINI)["supports_effort"], false);

    // у Gemini усилия нет, неизвестная модель и неверное значение — ошибки
    for (body, status) in [
        (
            json!({"model": GEMINI, "effort": "low"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"model": "nope", "effort": "low"}),
            StatusCode::NOT_FOUND,
        ),
        (
            json!({"model": SONNET, "effort": "turbo"}),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let r = rig.put_setting(body.clone()).await;
        assert_eq!(r.status, status, "{body}: {:?}", r.body);
    }

    let put = |effort: Value| rig.put_setting(json!({"model": SONNET, "effort": effort}));
    let r = put(json!("low")).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);

    // новый диалог берёт усилие из настроек и посылает его Claude (Gemini ничего не получает)
    let id = rig.start("запрос").await["id"].as_i64().unwrap();
    assert_eq!(
        rig.requests("/v1/messages")[0]["output_config"]["effort"],
        "low"
    );
    assert!(
        rig.requests("generateContent")[0]
            .get("output_config")
            .is_none()
    );

    // смена настройки не трогает начатый диалог: следующий ход идёт с тем же усилием, иначе сбился бы кэш и оценка относилась бы к другому режиму
    assert_eq!(put(json!("high")).await.status, StatusCode::OK);
    assert_eq!(
        rig.post(
            &format!("/v1/admin/arena/battles/{id}/turns"),
            json!({"text": "ещё"})
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        rig.requests("/v1/messages")[1]["output_config"]["effort"],
        "low"
    );
    // а новый диалог уже с новым
    rig.start("другой запрос").await;
    assert_eq!(
        rig.requests("/v1/messages")[2]["output_config"]["effort"],
        "high"
    );

    // оценка раскрывает усилие, сводка группирует по нему
    let voted = rig
        .post(
            &format!("/v1/admin/arena/battles/{id}/vote"),
            json!({"vote": "tie"}),
        )
        .await;
    let reveal = &voted.body["reveal"];
    let claude_effort = if reveal["model_a"] == SONNET {
        &reveal["effort_a"]
    } else {
        &reveal["effort_b"]
    };
    assert_eq!(claude_effort, "low");
    let stats = rig.get("/v1/admin/arena/stats").await;
    let rows = stats.body["models"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|r| r["model"] == SONNET && r["effort"] == "low"),
        "{rows:?}"
    );
    assert!(
        rows.iter()
            .any(|r| r["model"] == GEMINI && r["effort"].is_null()),
        "{rows:?}"
    );

    // вернуть умолчание
    assert_eq!(put(json!(null)).await.status, StatusCode::OK);
    let s = rig.get("/v1/admin/arena/settings").await;
    assert!(
        s.body["models"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["effort"].is_null())
    );
}

/// Модели можно выбрать для диалога: одна выбранная из нескольких подключённых — одиночный диалог именно с ней (Claude, который отказывает,
/// в пару не попадёт); неизвестная модель — 400.
#[sqlx::test]
async fn a_chosen_model_gives_a_solo_battle_even_with_several_configured(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    rig.llm.on("generateContent", vec![gemini("ответ Gemini")]);
    let r = rig
        .post(
            "/v1/admin/arena/battles",
            json!({"text": "что посмотреть", "persona": "kai", "models": [GEMINI]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["solo"], true);
    assert_eq!(r.body["reveal"]["model_a"], GEMINI);
    assert_eq!(r.body["turns"][0]["a"]["text"], "ответ Gemini");
    assert!(
        !rig.llm.seen().iter().any(|s| s.path == "/v1/messages"),
        "к Claude запроса не было"
    );
    let bad = rig
        .post(
            "/v1/admin/arena/battles",
            json!({"text": "что посмотреть", "models": ["gpt-unknown"]}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
}

#[sqlx::test]
async fn connections_keep_keys_private_and_refresh_models(pool: PgPool) {
    let rig = rig(
        pool.clone(),
        &[(
            "LLM_MASTER_KEY",
            "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=",
        )],
    )
    .await;
    let denied = rig
        .app
        .call(
            Method::GET,
            "/v1/admin/arena/connections",
            Some(TOK_ADMIN),
            None,
            None,
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    let path = "/v1/admin/arena/connections";
    let mut body = json!({"id":"fast","protocol":"messages","endpoint":"https://shop.example/anthropic/v1/",
        "models":["deepseek-fast","deepseek-pro"],"api_key":"test-key-not-in-responses"});
    let saved = rig.put(path, body.clone()).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    for resp in [saved, rig.get(path).await] {
        let text = resp.body.to_string();
        assert!(!text.contains("test-key-not-in-responses") && !text.contains("sk-test-anthropic"));
    }
    let base = anime_api::services::llm::Llm::new(rig.app.config.llm.clone());
    let active = anime_api::services::llm::registry::load(&pool, &base)
        .await
        .unwrap();
    let gateway = &active.config().gateways["fast:deepseek-fast"];
    assert_eq!(gateway.key, "test-key-not-in-responses");
    assert_eq!(gateway.endpoint, "https://shop.example/anthropic/v1");
    assert!(matches!(
        gateway.protocol,
        anime_api::services::llm::Protocol::Messages
    ));
    let bytes: Vec<u8> =
        sqlx::query_scalar("select secret from arena.llm_connections where id='fast'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("test-key-not-in-responses"));
    let audit: String = sqlx::query_scalar(
        "select after_data::text from hub.audit_log where action='llm.connection'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!audit.contains("test-key-not-in-responses"));
    let select = json!({"model":"fast:deepseek-fast"});
    for url in ["/v1/admin/arena/digest-model", "/v1/admin/arena/site-model"] {
        assert_eq!(rig.put(url, select.clone()).await.status, StatusCode::OK);
    }
    assert_eq!(
        rig.get("/v1/admin/arena/settings").await.body["site_model"],
        "fast:deepseek-fast"
    );
    assert_eq!(
        rig.get(path).await.body["digest_model"],
        "fast:deepseek-fast"
    );
    body["api_key"] = Value::Null;
    body["models"] = json!(["deepseek-fast"]);
    assert_eq!(rig.put(path, body.clone()).await.status, StatusCode::OK);
    body["endpoint"] = json!("https://other.example");
    assert_eq!(
        rig.put(path, body.clone()).await.status,
        StatusCode::BAD_REQUEST
    );
    body["api_key"] = json!("rotated");
    body["endpoint"] = json!("http://127.0.0.1");
    assert_eq!(
        rig.put(path, body.clone()).await.status,
        StatusCode::BAD_REQUEST
    );
    body["remove"] = json!(true);
    assert_eq!(rig.put(path, body).await.status, StatusCode::OK);
    assert!(rig.get("/v1/admin/arena/settings").await.body["site_model"].is_null());
    assert_eq!(
        rig.put("/v1/admin/arena/digest-model", select).await.status,
        StatusCode::BAD_REQUEST
    );
}

#[sqlx::test]
async fn saving_legacy_connection_survives_removal_of_env_credentials(pool: PgPool) {
    use anime_api::services::llm::{Llm, LlmConfig, registry};
    let master = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
    let rig = rig(
        pool.clone(),
        &[
            ("LLM_MASTER_KEY", master),
            ("DEEPSEEK_API_KEY", "legacy-test"),
            ("DEEPSEEK_MODEL", "ds"),
        ],
    )
    .await;
    let path = "/v1/admin/arena/connections";
    let mut entry = json!({"id":"deepseek","endpoint":"https://api.deepseek.com","protocol":"openai","models":["ds"]});
    assert_eq!(rig.put(path, entry.clone()).await.status, StatusCode::OK);
    let after = Llm::new(
        LlmConfig::from_vars(&|k| (k == "LLM_MASTER_KEY").then(|| master.into())).unwrap(),
    );
    assert_eq!(
        registry::load(&pool, &after)
            .await
            .unwrap()
            .config()
            .gateways["deepseek:ds"]
            .key,
        "legacy-test"
    );
    entry["remove"] = json!(true);
    assert_eq!(rig.put(path, entry).await.status, StatusCode::OK);
    assert!(!rig.get(path).await.body.to_string().contains("deepseek"));
    assert!(
        registry::load(&pool, &after)
            .await
            .unwrap()
            .config()
            .models
            .is_empty()
    );
}
