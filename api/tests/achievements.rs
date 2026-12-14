//! Награды за поведение и тайтлы: правила из БД, выданное не пропадает, правила правятся из админки с аудитом.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

mod common;

use axum::http::{Method, StatusCode};
use common::{
    Resp, TOK_ADMIN, TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const U: i64 = 9301;

async fn title(app: &TestApp, id: i64) -> i64 {
    app.seed(&Fixture::new(id, &format!("T{id}"), &format!("Т{id}"), "released").episodes(12, 12))
        .await
}

async fn entry(app: &TestApp, user: i64, title: i64, status: &str, progress: i32) {
    sqlx::query(
        "insert into diary.entries (user_id, title_id, status, progress) values ($1, $2, $3, $4)",
    )
    .bind(user)
    .bind(title)
    .bind(status)
    .bind(progress)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn collection(app: &TestApp, user: i64) -> Value {
    app.get("/v1/me/achievements", TOK_DIARY, user).await.body
}

fn find(v: &Value, code: &str) -> Value {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == code)
        .unwrap_or_else(|| panic!("нет {code}: {v}"))
        .clone()
}

async fn admin(app: &TestApp, m: Method, path: &str, body: Option<Value>) -> Resp {
    app.call(m, path, Some(TOK_ADMIN), None, body).await
}

fn rule(goal: i32) -> Value {
    json!({"kind": "planned_pile", "params": {}, "goal": goal, "rarity": "uncommon", "icon": "calendar",
           "title": "Вечный план", "condition": "Накопить тайтлы в планах", "enabled": true, "reason": "Проверка"})
}

#[sqlx::test]
async fn behaviour_awards_follow_visible_titles_and_are_never_taken_back(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let uid = app.user_id(U).await;
    // правило «Вечный план» на двух тайтлах вместо пятидесяти: правка данных, а не кода
    assert_eq!(
        admin(
            &app,
            Method::PUT,
            "/v1/admin/achievements/rules/eternal_plan",
            Some(rule(2))
        )
        .await
        .status,
        StatusCode::OK
    );
    let mut ids = Vec::new();
    for n in 0..2 {
        let id = title(&app, 91000 + n).await;
        entry(&app, uid, id, "planned", 0).await;
        ids.push(id);
    }
    let first = collection(&app, U).await;
    let plan = find(&first, "eternal_plan");
    assert_eq!(
        (
            plan["unlocked"].clone(),
            plan["progress"].clone(),
            plan["goal"].clone()
        ),
        (json!(true), json!(2), json!(2))
    );
    assert_eq!(
        plan["reveal"]["title"], "Вечный план",
        "после получения название и условие видны"
    );
    let at = plan["unlocked_at"].clone();
    assert!(at.is_string());
    sqlx::query("update catalog.titles set is_hidden = true where id = any($1)")
        .bind(&ids)
        .execute(&app.pool)
        .await
        .unwrap();
    let later = find(&collection(&app, U).await, "eternal_plan");
    assert_eq!(later["progress"], 0, "прогресс честный");
    assert_eq!(
        (later["unlocked"].clone(), later["unlocked_at"].clone()),
        (json!(true), at),
        "полученное не пропадает"
    );
    // у другого человека ничего не выдано, секреты закрыты
    let other = find(&collection(&app, U + 1).await, "secret_6");
    assert_eq!(
        (other["hidden"].clone(), other["reveal"].clone()),
        (json!(true), Value::Null)
    );
}

#[sqlx::test]
async fn early_drops_and_comebacks_come_from_statuses_and_events(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let uid = app.user_id(U).await;
    for n in 0..10 {
        let id = title(&app, 92000 + n).await;
        entry(&app, uid, id, "dropped", if n < 9 { 2 } else { 6 }).await; // девять до третьей серии, один позже
    }
    let early = find(&collection(&app, U).await, "secret_4");
    assert_eq!(early["hidden"], true, "девять из десяти: ещё закрыто");
    let ninth = title(&app, 92100).await;
    entry(&app, uid, ninth, "dropped", 3).await;
    assert_eq!(
        find(&collection(&app, U).await, "trial_run")["unlocked"],
        true
    );
    // вернулся: событие о том, что тайтл бросали, и теперь он досмотрен
    let back = title(&app, 92200).await;
    entry(&app, uid, back, "completed", 12).await;
    assert_eq!(find(&collection(&app, U).await, "secret_5")["hidden"], true);
    sqlx::query("insert into diary.events (user_id, title_id, kind, payload) values ($1, $2, 'status', '{\"from\":\"watching\",\"to\":\"dropped\"}')")
        .bind(uid)
        .bind(back)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        find(&collection(&app, U).await, "prodigal")["unlocked"],
        true
    );
}

#[sqlx::test]
async fn rules_are_edited_by_admins_only_validated_and_audited(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let path = "/v1/admin/achievements/rules";
    assert_eq!(
        app.call(Method::GET, path, Some(TOK_DIARY), Some(U), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.call(
            Method::PUT,
            &format!("{path}/eternal_plan"),
            Some(TOK_DIARY),
            Some(U),
            Some(rule(2))
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let list = admin(&app, Method::GET, path, None).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(
        list.body.as_array().unwrap().len(),
        6,
        "шесть правил из миграции"
    );
    let bad = |mut r: Value, key: &str, v: Value| {
        r[key] = v;
        r
    };
    for body in [
        bad(rule(2), "kind", json!("nope")),
        bad(rule(2), "params", json!({"x": 1})),
        bad(rule(2), "icon", json!("rocket")),
        bad(rule(2), "rarity", json!("divine")),
        bad(rule(2), "goal", json!(0)),
        bad(rule(2), "title", json!("  ")),
        bad(rule(2), "reason", json!("")),
    ] {
        assert_eq!(
            admin(
                &app,
                Method::PUT,
                &format!("{path}/eternal_plan"),
                Some(body.clone())
            )
            .await
            .status,
            StatusCode::BAD_REQUEST,
            "{body}"
        );
    }
    assert_eq!(
        admin(
            &app,
            Method::PUT,
            &format!("{path}/Bad-Code"),
            Some(rule(2))
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    // новое правило получает следующий номер и сразу появляется закрытым секретом
    let new = json!({"kind": "titles", "params": {"ids": ["1535"]}, "goal": 1, "rarity": "legendary", "icon": "paw",
                     "title": "Тетрадь", "condition": "Досмотреть «Тетрадь смерти»", "enabled": true, "reason": "Новая награда"});
    let made = admin(&app, Method::PUT, &format!("{path}/death_note"), Some(new)).await;
    assert_eq!(
        (made.status, made.body["position"].clone()),
        (StatusCode::OK, json!(7)),
        "{}",
        made.body
    );
    let items = collection(&app, U).await;
    assert_eq!(find(&items, "secret_7")["hidden"], true);
    assert!(
        !items.to_string().contains("death_note") && !items.to_string().contains("Тетрадь"),
        "закрытое не утекает"
    );
    // выключенное правило исчезает из коллекции, но остаётся в списке
    let off = json!({"kind": "returned", "params": {}, "goal": 1, "rarity": "rare", "icon": "heart", "title": "Блудный зритель", "condition": "Вернуться", "enabled": false, "reason": "Пауза"});
    assert_eq!(
        admin(&app, Method::PUT, &format!("{path}/prodigal"), Some(off))
            .await
            .status,
        StatusCode::OK
    );
    assert!(
        !collection(&app, U).await["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == "secret_5")
    );
    let n: i64 = sqlx::query_scalar(
        "select count(*) from hub.audit_log where action = 'achievement_rule.put'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(n, 2, "аудит по каждому изменению");
}
