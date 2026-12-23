//! ИИ-чат маскота на сайте (R16) через HTTP: доступ по тарифу, модель сайта из админки, служебная строка с названиями → карточки каталога,
//! дневной лимит и возврат хода, когда модель не ответила. Поставщики заменены сервером-заглушкой. Нужны DATABASE_URL и TEST_REDIS_URL.

use crate::common;

use axum::http::Method;
use axum::http::StatusCode;
use common::Resp;
use common::admin_rig::{ADMIN_TG, GEMINI, Rig, gemini, rig};
use common::admin_session::marker;
use common::mock::Reply;
use serde_json::{Value, json};
use sqlx::PgPool;

const AI: &str = "/v1/me/recommendations/ai";

/// Сайт ходит в `/v1/me/*` сессией сайта, админка — админской: здесь обе у одного человека.
async fn me(rig: &Rig, body: Option<Value>) -> Resp {
    let (method, extra) = match body {
        Some(_) => (Method::POST, marker().to_vec()),
        None => (Method::GET, Vec::new()),
    };
    rig.app
        .session_call(method, AI, Some(&rig.site), &extra, body)
        .await
}

#[sqlx::test]
async fn the_mascot_answers_pro_users_with_the_site_model_and_catalog_cards(pool: PgPool) {
    let rig = rig(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    rig.seed_diary(5001, "Steins;Gate", "Врата Штейна", 10)
        .await;
    let shown = rig.catalog_title(300, 5000).await;

    // без тарифа: недоступно, вопрос — 403
    let s = me(&rig, None).await;
    assert_eq!(s.status, StatusCode::OK, "{:?}", s.body);
    assert_eq!(
        (s.body["available"].clone(), s.body["reason"].clone()),
        (json!(false), json!("plan"))
    );
    assert_eq!(s.body["personas"], json!(["aya", "rei", "yuki", "kai"]));
    assert_eq!(
        (
            s.body["max_history"].clone(),
            s.body["max_text_chars"].clone()
        ),
        (json!(12), json!(1000))
    );
    let r = me(&rig, Some(json!({"text": "что посмотреть"}))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);

    let g = rig.app.grant_pro(ADMIN_TG, 30).await;
    assert!(g.status.is_success(), "{:?}", g.body);
    let s = me(&rig, None).await;
    assert_eq!(
        (s.body["available"].clone(), s.body["limit"].clone()),
        (json!(true), json!(30))
    );

    // модель сайта выбирает админ: одна на всех
    let set = rig
        .put("/v1/admin/arena/site-model", json!({"model": GEMINI}))
        .await;
    assert_eq!(set.status, StatusCode::OK, "{:?}", set.body);
    assert_eq!(set.body["site_model"], GEMINI);
    let bad = rig
        .put("/v1/admin/arena/site-model", json!({"model": "nope"}))
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);

    rig.llm.on(
        "generateContent",
        vec![
            gemini("Смотри «Каталог 300» — тебе зайдёт.\nТАЙТЛЫ: Cat 300 | Такого тайтла нет"),
            // второй вопрос: модель не ответила
            Reply::status(400),
        ],
    );
    let r = me(
            &rig,
            Some(json!({"text": "что-то вроде Врат Штейна", "persona": "rei",
                   "history": [{"role": "user", "text": "привет"}, {"role": "assistant", "text": "привет!"}]})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        r.body["text"], "Смотри «Каталог 300» — тебе зайдёт.",
        "служебная строка убрана"
    );
    let picks: Vec<i64> = r.body["picks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_i64().unwrap())
        .collect();
    assert_eq!(picks, vec![shown], "найден только тайтл из каталога");
    assert_eq!(r.body["remaining"], 29);
    let seen = rig.llm.seen();
    assert!(
        !seen.iter().any(|s| s.path == "/v1/messages"),
        "Claude не вызывался: модель сайта — Gemini"
    );
    let body: Value = serde_json::from_str(
        &seen
            .iter()
            .find(|s| s.path.contains("generateContent"))
            .unwrap()
            .body,
    )
    .unwrap();
    let system = body["systemInstruction"].to_string();
    assert!(
        system.contains(anime_mascots::Mascot::Rei.character().samples[0])
            && system.contains("ТАЙТЛЫ:")
            && system.contains("Врата Штейна")
            // после дневника и служебного правила модель последним читает, кто она
            && system.rfind("отвечаешь ты, Рэй") > system.rfind("ТАЙТЛЫ:"),
        "{system}"
    );
    assert_eq!(
        body["contents"].as_array().unwrap().len(),
        3,
        "история и вопрос"
    );

    // модель не ответила — 503, ход не засчитан
    let r = me(&rig, Some(json!({"text": "ещё"}))).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{:?}", r.body);
    assert_eq!(me(&rig, None).await.body["remaining"], 29);

    let long = me(&rig, Some(json!({"text": "x".repeat(1001)}))).await;
    assert_eq!(long.status, StatusCode::BAD_REQUEST);
}
