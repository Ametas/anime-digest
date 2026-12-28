//! Друзья, M1: приглашения, связи, блокировка, лимиты, видимость по умолчанию, неразличимость отказов, гонки, каскад.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{Resp, TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

pub const A: i64 = 7001;
pub const B: i64 = 7002;
pub const C: i64 = 7003;

pub async fn call(app: &TestApp, m: Method, path: &str, user: i64, body: Option<Value>) -> Resp {
    app.call(m, path, Some(TOK_DIARY), Some(user), body).await
}

pub async fn invite(app: &TestApp, user: i64, body: Value) -> String {
    let r = call(
        app,
        Method::POST,
        "/v1/me/friends/invites",
        user,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["code"].as_str().unwrap().to_string()
}

pub async fn accept(app: &TestApp, user: i64, code: &str) -> Resp {
    call(
        app,
        Method::POST,
        "/v1/me/friends/invites/accept",
        user,
        Some(json!({"code": code})),
    )
    .await
}

/// Подружить двоих: A приглашает, B принимает. Возвращает `link_id`.
pub async fn befriend(app: &TestApp, a: i64, b: i64) -> i64 {
    let code = invite(app, a, json!({})).await;
    let r = accept(app, b, &code).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["link_id"].as_i64().unwrap()
}

pub async fn friends(app: &TestApp, user: i64) -> Value {
    call(app, Method::GET, "/v1/me/friends", user, None)
        .await
        .body
}

async fn setup(pool: PgPool) -> TestApp {
    let app = TestApp::new(pool).await;
    for (tg, name) in [(A, "Аня"), (B, "Боря"), (C, "Вика")] {
        let id = app.user_id(tg).await;
        sqlx::query("update hub.users set display_name = $2 where id = $1")
            .bind(id)
            .bind(name)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    app
}

#[sqlx::test]
async fn an_invite_is_previewed_then_accepted_consciously_and_makes_one_symmetric_link(
    pool: PgPool,
) {
    let app = setup(pool).await;
    let code = invite(&app, A, json!({})).await;
    let pre = call(
        &app,
        Method::POST,
        "/v1/me/friends/invites/preview",
        B,
        Some(json!({"code": code})),
    )
    .await;
    assert_eq!(pre.status, StatusCode::OK, "{:?}", pre.body);
    assert_eq!(pre.body["inviter_name"].as_str(), Some("Аня"));
    assert_eq!(
        friends(&app, B).await["items"].as_array().unwrap().len(),
        0,
        "предпросмотр ничего не создаёт"
    );
    let r = accept(&app, B, &code).await;
    assert_eq!(
        (r.status, r.body["created"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{:?}",
        r.body
    );
    let (fa, fb) = (friends(&app, A).await, friends(&app, B).await);
    assert_eq!(fa["items"][0]["name"].as_str(), Some("Боря"), "{fa}");
    assert_eq!(fb["items"][0]["name"].as_str(), Some("Аня"), "{fb}");
    assert_eq!(
        fa["items"][0]["link_id"], fb["items"][0]["link_id"],
        "одна связь на пару"
    );
    // по умолчанию всё закрыто в обе стороны
    for f in [&fa, &fb] {
        assert_eq!(
            (
                f["items"][0]["i_show"].as_str(),
                f["items"][0]["they_show"].as_str()
            ),
            (Some("none"), Some("none")),
            "{f}"
        );
    }
    // идемпотентно: повторное принятие не создаёт ничего нового и не тратит использование
    let again = accept(&app, B, &code).await;
    assert_eq!(
        (again.status, again.body["created"].as_bool()),
        (StatusCode::OK, Some(false)),
        "{:?}",
        again.body
    );
    assert_eq!(app.count("select count(*) from friends.links").await, 1);
    assert_eq!(
        app.count("select uses::bigint from friends.invites").await,
        1
    );
    // никаких Telegram-данных в ответах
    let text = fa.to_string();
    assert!(
        !text.contains("7001") && !text.contains("7002") && !text.contains("username"),
        "{text}"
    );
}

#[sqlx::test]
async fn every_reason_for_a_bad_invite_looks_the_same(pool: PgPool) {
    let app = setup(pool).await;
    let valid = invite(&app, A, json!({})).await;
    let expired = invite(&app, A, json!({})).await;
    sqlx::query("update friends.invites set expires_at = now() - interval '1 minute' where id = (select max(id) from friends.invites)").execute(&app.pool).await.unwrap();
    let revoked = invite(&app, A, json!({})).await;
    let rid: i64 = sqlx::query_scalar("select max(id) from friends.invites")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        call(
            &app,
            Method::DELETE,
            &format!("/v1/me/friends/invites/{rid}"),
            A,
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    let used = invite(&app, A, json!({})).await;
    assert_eq!(accept(&app, C, &used).await.status, StatusCode::OK);
    let mut seen = Vec::new();
    for code in [
        expired.as_str(),
        revoked.as_str(),
        used.as_str(),
        "aaaaaaaaaaaaaaaa",
        "not-a-code",
        "",
    ] {
        let r = accept(&app, B, code).await;
        seen.push((r.status, r.body.to_string()));
    }
    assert!(
        seen.iter().all(|s| s.0 == StatusCode::NOT_FOUND),
        "{seen:?}"
    );
    // тело ответа одинаково для всех причин (поле request_id может отличаться)
    let strip = |s: &str| -> Value {
        let mut v: Value = serde_json::from_str(s).unwrap();
        v.as_object_mut().unwrap().remove("request_id");
        v
    };
    for s in &seen[1..] {
        assert_eq!(strip(&s.1), strip(&seen[0].1), "{seen:?}");
    }
    // своё приглашение и заблокированный тоже неотличимы
    let own = accept(&app, A, &valid).await;
    assert_eq!(strip(&own.body.to_string()), strip(&seen[0].1));
    // валидный код всё ещё работает
    assert_eq!(accept(&app, B, &valid).await.status, StatusCode::OK);
}

#[sqlx::test]
async fn invites_have_a_limited_number_of_uses_a_term_and_can_be_revoked(pool: PgPool) {
    let app = setup(pool).await;
    let code = invite(&app, A, json!({"max_uses": 2, "days": 3})).await;
    assert_eq!(accept(&app, B, &code).await.status, StatusCode::OK);
    assert_eq!(accept(&app, C, &code).await.status, StatusCode::OK);
    let d = app.user_id(7004).await;
    let _ = d;
    assert_eq!(
        accept(&app, 7004, &code).await.status,
        StatusCode::NOT_FOUND,
        "использования исчерпаны"
    );
    let list = call(&app, Method::GET, "/v1/me/friends/invites", A, None)
        .await
        .body;
    assert_eq!(
        (
            list[0]["uses"].as_i64(),
            list[0]["max_uses"].as_i64(),
            list[0]["active"].as_bool()
        ),
        (Some(2), Some(2), Some(false)),
        "{list}"
    );
    assert!(
        !list.to_string().contains(&code),
        "список приглашений без кодов"
    );
    for bad in [
        json!({"days": 0}),
        json!({"days": 31}),
        json!({"max_uses": 0}),
        json!({"max_uses": 11}),
    ] {
        assert_eq!(
            call(&app, Method::POST, "/v1/me/friends/invites", A, Some(bad))
                .await
                .status,
            StatusCode::BAD_REQUEST
        );
    }
}

#[sqlx::test]
async fn parallel_accepts_of_a_single_use_invite_make_exactly_one_friend(pool: PgPool) {
    let app = setup(pool).await;
    let code = invite(&app, A, json!({})).await;
    let (app1, app2) = (app.clone_for_tasks(), app.clone_for_tasks());
    let (c1, c2) = (code.clone(), code.clone());
    let (r1, r2) = tokio::join!(accept(&app1, B, &c1), accept(&app2, C, &c2));
    let ok = [r1.status, r2.status]
        .iter()
        .filter(|s| **s == StatusCode::OK)
        .count();
    assert_eq!(ok, 1, "{:?} {:?}", r1.body, r2.body);
    assert_eq!(app.count("select count(*) from friends.links").await, 1);
}

#[sqlx::test]
async fn mutual_invites_do_not_create_duplicates_even_in_parallel(pool: PgPool) {
    let app = setup(pool).await;
    let (ca, cb) = (
        invite(&app, A, json!({})).await,
        invite(&app, B, json!({})).await,
    );
    let (app1, app2) = (app.clone_for_tasks(), app.clone_for_tasks());
    let (r1, r2) = tokio::join!(accept(&app1, B, &ca), accept(&app2, A, &cb));
    assert!(
        r1.status == StatusCode::OK && r2.status == StatusCode::OK,
        "{:?} {:?}",
        r1.body,
        r2.body
    );
    assert_eq!(app.count("select count(*) from friends.links").await, 1);
    assert_eq!(r1.body["link_id"], r2.body["link_id"]);
    assert_eq!(app.count("select count(*) from friends.grants").await, 2);
}

#[sqlx::test]
async fn code_guessing_is_rate_limited(pool: PgPool) {
    let app = setup(pool).await;
    let mut limited = 0;
    for _ in 0..14 {
        let r = accept(&app, B, "aaaaaaaaaaaaaaaa").await;
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            limited += 1;
        } else {
            assert_eq!(r.status, StatusCode::NOT_FOUND);
        }
    }
    assert!(limited >= 3, "после 10 попыток в минуту — 429: {limited}");
}

#[sqlx::test]
async fn visibility_is_set_per_friend_and_revoked_at_once(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    let put = |level: &str| {
        let app = &app;
        let path = format!("/v1/me/friends/{link}/prefs");
        let body = json!({"level": level});
        async move { call(app, Method::PUT, &path, A, Some(body)).await }
    };
    let r = put("ratings").await;
    assert_eq!(
        (r.status, r.body["i_show"].as_str()),
        (StatusCode::OK, Some("ratings")),
        "{:?}",
        r.body
    );
    assert_eq!(
        friends(&app, B).await["items"][0]["they_show"].as_str(),
        Some("ratings")
    );
    assert_eq!(
        friends(&app, A).await["items"][0]["they_show"].as_str(),
        Some("none"),
        "обратное направление не затронуто"
    );
    assert_eq!(put("none").await.body["i_show"].as_str(), Some("none"));
    assert_eq!(
        friends(&app, B).await["items"][0]["they_show"].as_str(),
        Some("none"),
        "отзыв сразу"
    );
    assert_eq!(
        call(
            &app,
            Method::PUT,
            &format!("/v1/me/friends/{link}/prefs"),
            A,
            Some(json!({"level": "everything"}))
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    // чужая и несуществующая связь: один и тот же 404
    let stranger = call(
        &app,
        Method::PUT,
        &format!("/v1/me/friends/{link}/prefs"),
        C,
        Some(json!({"level": "list"})),
    )
    .await;
    let missing = call(
        &app,
        Method::PUT,
        "/v1/me/friends/99999/prefs",
        C,
        Some(json!({"level": "list"})),
    )
    .await;
    assert_eq!(
        (stranger.status, missing.status),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
    assert_eq!(stranger.body["detail"], missing.body["detail"]);
}

#[sqlx::test]
async fn removing_a_friend_ends_access_for_both(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    call(
        &app,
        Method::PUT,
        &format!("/v1/me/friends/{link}/prefs"),
        A,
        Some(json!({"level": "list"})),
    )
    .await;
    assert_eq!(
        call(
            &app,
            Method::DELETE,
            &format!("/v1/me/friends/{link}"),
            B,
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    for u in [A, B] {
        assert_eq!(friends(&app, u).await["items"].as_array().unwrap().len(), 0);
        assert_eq!(
            call(
                &app,
                Method::GET,
                &format!("/v1/me/friends/{link}"),
                u,
                None
            )
            .await
            .status,
            StatusCode::NOT_FOUND
        );
    }
    assert_eq!(app.count("select count(*) from friends.grants").await, 0);
    assert_eq!(
        call(
            &app,
            Method::DELETE,
            &format!("/v1/me/friends/{link}"),
            B,
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn blocking_ends_access_and_stops_invites_without_telling_the_blocked(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    let before_b = app.events("friends.blocked").await;
    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("/v1/me/friends/{link}/block"),
            A,
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(app.events("friends.blocked").await, before_b + 1);
    // заблокированный видит то же, что чужой: нет друга
    assert_eq!(friends(&app, B).await["items"].as_array().unwrap().len(), 0);
    assert_eq!(
        call(
            &app,
            Method::GET,
            &format!("/v1/me/friends/{link}"),
            B,
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    // старые и новые приглашения блокирующего заблокированному не подходят
    let fresh = invite(&app, A, json!({})).await;
    assert_eq!(accept(&app, B, &fresh).await.status, StatusCode::NOT_FOUND);
    // и наоборот: приглашение заблокированного блокирующему тоже
    let from_b = invite(&app, B, json!({})).await;
    assert_eq!(accept(&app, A, &from_b).await.status, StatusCode::NOT_FOUND);
    // ни одного уведомления заблокированному
    assert_eq!(
        app.count("select count(*) from friends.notices where kind <> 'invite_accepted'")
            .await,
        0
    );
    // снятие блокировки дружбу не возвращает
    let blocks = call(&app, Method::GET, "/v1/me/friends/blocks", A, None)
        .await
        .body;
    assert_eq!(blocks.as_array().unwrap().len(), 1);
    let id = blocks[0]["id"].as_i64().unwrap();
    assert_eq!(
        call(
            &app,
            Method::DELETE,
            &format!("/v1/me/friends/blocks/{id}"),
            A,
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(friends(&app, A).await["items"].as_array().unwrap().len(), 0);
    assert_eq!(
        accept(&app, B, &fresh).await.status,
        StatusCode::OK,
        "после снятия новое принятие возможно"
    );
}

#[sqlx::test]
async fn plan_limits_cap_friends_and_daily_invites_and_free_the_slot_on_removal(pool: PgPool) {
    let app = setup(pool).await;
    sqlx::query("update billing.plan_features set int_limit = 1 where plan_code = 'free' and feature_key = 'friends.max_friends'").execute(&app.pool).await.unwrap();
    let link = befriend(&app, A, B).await;
    // у A место кончилось: C (с местом) не может принять его приглашение, и причина неотличима от «недействительно»
    let code = invite(&app, A, json!({})).await;
    let r = accept(&app, C, &code).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    // у принимающего лимит исчерпан — понятный отказ
    let from_c = invite(&app, C, json!({})).await;
    let r = accept(&app, B, &from_c).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{:?}", r.body);
    // после удаления место свободно
    call(
        &app,
        Method::DELETE,
        &format!("/v1/me/friends/{link}"),
        A,
        None,
    )
    .await;
    assert_eq!(accept(&app, C, &code).await.status, StatusCode::OK);
    // суточный лимит приглашений
    sqlx::query("update billing.plan_features set int_limit = 2 where plan_code = 'free' and feature_key = 'friends.invites_day'").execute(&app.pool).await.unwrap();
    let d = 7010;
    app.user_id(d).await;
    invite(&app, d, json!({})).await;
    invite(&app, d, json!({})).await;
    let r = call(
        &app,
        Method::POST,
        "/v1/me/friends/invites",
        d,
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{:?}", r.body);
}

/// Имя друга берётся из Telegram: бот передаёт его в bot-state, и без этого друзья видели бы всех «Без имени».
#[sqlx::test]
async fn the_friend_name_comes_from_the_telegram_name_the_bot_reports(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let id = app.user_id(B).await;
    let before: Option<String> =
        sqlx::query_scalar("select display_name from hub.users where id = $1")
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(before, None);
    befriend(&app, A, B).await;
    assert_eq!(
        friends(&app, A).await["items"][0]["name"].as_str(),
        Some("Без имени")
    );
    let r = call(
        &app,
        Method::POST,
        "/v1/me/bot-state",
        B,
        Some(json!({"event": "seen", "display_name": "  Борис Иванов  "})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        friends(&app, A).await["items"][0]["name"].as_str(),
        Some("Борис Иванов")
    );
    // своё имя (alias) главнее имени из Telegram и не затирается следующим обращением
    call(
        &app,
        Method::PUT,
        "/v1/me/friends/settings",
        B,
        Some(json!({"alias": "Бора", "accept_shares": true})),
    )
    .await;
    call(
        &app,
        Method::POST,
        "/v1/me/bot-state",
        B,
        Some(json!({"event": "seen", "display_name": "Борис Иванов"})),
    )
    .await;
    assert_eq!(
        friends(&app, A).await["items"][0]["name"].as_str(),
        Some("Бора")
    );
}

#[sqlx::test]
async fn alias_replaces_the_hub_name_and_nothing_private_leaks(pool: PgPool) {
    let app = setup(pool).await;
    befriend(&app, A, B).await;
    let r = call(
        &app,
        Method::PUT,
        "/v1/me/friends/settings",
        B,
        Some(json!({"alias": "  Бора  ", "accept_shares": true})),
    )
    .await;
    assert_eq!(
        (r.status, r.body["alias"].as_str()),
        (StatusCode::OK, Some("Бора")),
        "{:?}",
        r.body
    );
    assert_eq!(
        friends(&app, A).await["items"][0]["name"].as_str(),
        Some("Бора")
    );
    call(
        &app,
        Method::PUT,
        "/v1/me/friends/settings",
        B,
        Some(json!({"alias": "", "accept_shares": true})),
    )
    .await;
    assert_eq!(
        friends(&app, A).await["items"][0]["name"].as_str(),
        Some("Боря"),
        "пустой alias возвращает имя из хаба"
    );
    let long = "я".repeat(33);
    assert_eq!(
        call(
            &app,
            Method::PUT,
            "/v1/me/friends/settings",
            B,
            Some(json!({"alias": long, "accept_shares": true}))
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
}

#[sqlx::test]
async fn deleting_an_account_removes_every_trace_of_friendship(pool: PgPool) {
    let app = setup(pool).await;
    let b_id = app.user_id(B).await;
    let link = befriend(&app, A, B).await;
    call(
        &app,
        Method::PUT,
        &format!("/v1/me/friends/{link}/prefs"),
        B,
        Some(json!({"level": "history"})),
    )
    .await;
    invite(&app, B, json!({})).await;
    call(
        &app,
        Method::PUT,
        "/v1/me/friends/settings",
        B,
        Some(json!({"alias": "x", "accept_shares": false})),
    )
    .await;
    sqlx::query("delete from hub.users where id = $1")
        .bind(b_id)
        .execute(&app.pool)
        .await
        .unwrap();
    for (table, filter) in [
        ("links", "user_a = $1 or user_b = $1"),
        ("grants", "owner_id = $1 or friend_id = $1"),
        ("invites", "owner_id = $1"),
        ("invite_uses", "user_id = $1"),
        ("settings", "user_id = $1"),
        ("blocks", "blocker_id = $1 or blocked_id = $1"),
        ("shares", "sender_id = $1 or recipient_id = $1"),
        ("notices", "user_id = $1"),
    ] {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "select count(*) from friends.{table} where {filter}"
        )))
        .bind(b_id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
        assert_eq!(n, 0, "{table}: следы удалённого пользователя");
    }
    assert_eq!(
        friends(&app, A).await["items"].as_array().unwrap().len(),
        0,
        "у A друга больше нет"
    );
    // у A не осталось ничего, связанного с B (кроме уведомления, адресованного самому A)
    assert_eq!(app.count("select count(*) from friends.grants").await, 0);
}

#[sqlx::test]
async fn events_are_written_once_per_action_without_names_or_diaries(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    call(
        &app,
        Method::PUT,
        &format!("/v1/me/friends/{link}/prefs"),
        A,
        Some(json!({"level": "list"})),
    )
    .await;
    assert_eq!(app.events("friends.invite_created").await, 1);
    assert_eq!(app.events("friends.link_created").await, 1);
    assert_eq!(app.events("friends.visibility_changed").await, 1);
    // откат: приглашение недействительно — событий не прибавилось
    let n = app.events("friends.link_created").await;
    let _ = accept(&app, C, "aaaaaaaaaaaaaaaa").await;
    assert_eq!(app.events("friends.link_created").await, n);
    let all: Vec<Value> =
        sqlx::query_scalar("select payload from hub.outbox where topic like 'friends.%'")
            .fetch_all(&app.pool)
            .await
            .unwrap();
    // случайные id событий и метки времени не проверяем: в UUID цифры «7001» встречаются случайно, и тест изредка падал
    let content: Vec<Value> = all
        .iter()
        .map(|e| json!({"topic": e["topic"], "user_id": e["user_id"], "data": e["data"]}))
        .collect();
    let text = serde_json::to_string(&content).unwrap();
    for secret in ["Аня", "Боря", "7001", "7002", "alias"] {
        assert!(!text.contains(secret), "{secret} в событиях: {text}");
    }
}

// ---------- M2: отправка тайтла другу ----------

use common::shiki::Fixture;

async fn title(app: &TestApp, id: i64) -> i64 {
    app.seed(&Fixture::new(
        id,
        &format!("Show {id}"),
        &format!("Шоу {id}"),
        "ongoing",
    ))
    .await
}

async fn send(app: &TestApp, user: i64, link: i64, title: i64) -> Resp {
    call(
        app,
        Method::POST,
        &format!("/v1/me/friends/{link}/shares"),
        user,
        Some(json!({"title_id": title})),
    )
    .await
}

async fn incoming(app: &TestApp, user: i64) -> Value {
    call(app, Method::GET, "/v1/me/friends/shares", user, None)
        .await
        .body
}

#[sqlx::test]
async fn a_sent_title_is_accepted_into_the_diary_by_the_usual_rules(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    let t = title(&app, 30001).await;
    let r = send(&app, A, link, t).await;
    assert_eq!(
        (r.status, r.body["created"].as_bool()),
        (StatusCode::CREATED, Some(true)),
        "{:?}",
        r.body
    );
    // повтор той же рекомендации идемпотентен и лимит не тратит
    let again = send(&app, A, link, t).await;
    assert_eq!(
        (again.body["created"].as_bool(), &again.body["share_id"]),
        (Some(false), &r.body["share_id"])
    );
    let inc = incoming(&app, B).await;
    assert_eq!(
        (
            inc.as_array().unwrap().len(),
            inc[0]["from_name"].as_str(),
            inc[0]["title"]["id"].as_i64()
        ),
        (1, Some("Аня"), Some(t)),
        "{inc}"
    );
    let id = inc[0]["id"].as_i64().unwrap();
    let acc = call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/shares/{id}/accept"),
        B,
        None,
    )
    .await;
    assert_eq!(
        (acc.status, acc.body["added"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{:?}",
        acc.body
    );
    assert_eq!(
        app.count("select count(*) from diary.entries where status = 'planned'")
            .await,
        1
    );
    // повторное нажатие — тот же успех без нового добавления
    let dup = call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/shares/{id}/accept"),
        B,
        None,
    )
    .await;
    assert_eq!(
        (dup.status, dup.body["added"].as_bool()),
        (StatusCode::OK, Some(false))
    );
    assert_eq!(incoming(&app, B).await.as_array().unwrap().len(), 0);
    assert_eq!(app.events("friends.share_sent").await, 1);
    assert_eq!(app.events("friends.share_accepted").await, 1);
    assert_eq!(
        app.count("select count(*) from friends.notices where kind = 'share_received'")
            .await,
        1
    );
}

#[sqlx::test]
async fn the_diary_limit_and_duplicates_apply_to_accepted_titles(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    sqlx::query("update billing.plan_features set int_limit = 1 where plan_code = 'free' and feature_key = 'diary.max_entries'").execute(&app.pool).await.unwrap();
    let (t1, t2) = (title(&app, 30011).await, title(&app, 30012).await);
    for t in [t1, t2] {
        send(&app, A, link, t).await;
    }
    let inc = incoming(&app, B).await;
    let ids: Vec<i64> = inc
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_i64().unwrap())
        .collect();
    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("/v1/me/friends/shares/{}/accept", ids[0]),
            B,
            None
        )
        .await
        .status,
        StatusCode::OK
    );
    let over = call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/shares/{}/accept", ids[1]),
        B,
        None,
    )
    .await;
    assert_eq!(
        over.status,
        StatusCode::TOO_MANY_REQUESTS,
        "лимит дневника: {:?}",
        over.body
    );
    assert_eq!(
        incoming(&app, B).await.as_array().unwrap().len(),
        1,
        "отказ оставляет рекомендацию ожидающей"
    );
}

#[sqlx::test]
async fn adult_titles_are_never_sent_but_violent_ones_are(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    let adult = app
        .seed(&Fixture::new(30021, "Adult", "Взрослое", "released").rating("rx"))
        .await;
    let violent = app
        .seed(&Fixture::new(30022, "Violent", "Жестокое", "released").rating("r_plus"))
        .await;
    let r = send(&app, A, link, adult).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let missing = send(&app, A, link, 987_654_321).await;
    assert_eq!(
        (missing.status, &missing.body["detail"]),
        (StatusCode::CONFLICT, &r.body["detail"]),
        "скрытый и несуществующий неразличимы"
    );
    assert_eq!(
        send(&app, A, link, violent).await.status,
        StatusCode::CREATED,
        "насилие допустимо"
    );
    assert_eq!(app.count("select count(*) from friends.shares").await, 1);
}

#[sqlx::test]
async fn only_friends_can_send_and_blocking_or_removal_withdraws_everything_pending(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    let t = title(&app, 30031).await;
    // посторонний (C) через чужую связь и несуществующая связь — один и тот же 404
    let s1 = send(&app, C, link, t).await;
    let s2 = send(&app, C, 99999, t).await;
    assert_eq!(
        (s1.status, s2.status),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
    assert_eq!(s1.body["detail"], s2.body["detail"]);
    send(&app, A, link, t).await;
    assert_eq!(incoming(&app, B).await.as_array().unwrap().len(), 1);
    call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/{link}/block"),
        B,
        None,
    )
    .await;
    assert_eq!(
        incoming(&app, B).await.as_array().unwrap().len(),
        0,
        "блокировка гасит ожидающие"
    );
    assert_eq!(app.count("select count(*) from friends.notices where state = 'skipped' and skip_reason = 'unfriended'").await, 1);
    assert_eq!(
        send(&app, A, link, t).await.status,
        StatusCode::NOT_FOUND,
        "заблокированному отправлять нельзя"
    );
}

#[sqlx::test]
async fn daily_and_per_friend_limits_cap_the_sender(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    sqlx::query("update billing.plan_features set int_limit = 2 where plan_code = 'free' and feature_key = 'friends.shares_day'").execute(&app.pool).await.unwrap();
    let ts: Vec<i64> = {
        let mut v = Vec::new();
        for i in 0..4 {
            v.push(title(&app, 30040 + i).await);
        }
        v
    };
    assert_eq!(send(&app, A, link, ts[0]).await.status, StatusCode::CREATED);
    assert_eq!(
        send(&app, A, link, ts[0]).await.body["created"].as_bool(),
        Some(false),
        "повтор лимит не тратит"
    );
    assert_eq!(send(&app, A, link, ts[1]).await.status, StatusCode::CREATED);
    let over = send(&app, A, link, ts[2]).await;
    assert_eq!(
        over.status,
        StatusCode::TOO_MANY_REQUESTS,
        "суточный лимит: {:?}",
        over.body
    );
    // ожидающих от одного друга к одному получателю не больше пяти
    sqlx::query("update billing.plan_features set int_limit = 50 where plan_code = 'free' and feature_key = 'friends.shares_day'").execute(&app.pool).await.unwrap();
    for i in 0..4 {
        let t = title(&app, 30050 + i).await;
        send(&app, A, link, t).await;
    }
    let extra = title(&app, 30060).await;
    let r = send(&app, A, link, extra).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{:?}", r.body);
}

#[sqlx::test]
async fn disabling_acceptance_hides_shares_from_the_recipient_and_the_sender_cannot_tell(
    pool: PgPool,
) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    let (t1, t2) = (title(&app, 30071).await, title(&app, 30072).await);
    // общий выключатель
    call(
        &app,
        Method::PUT,
        "/v1/me/friends/settings",
        B,
        Some(json!({"accept_shares": false})),
    )
    .await;
    let r1 = send(&app, A, link, t1).await;
    assert_eq!(r1.status, StatusCode::CREATED);
    assert_eq!(incoming(&app, B).await.as_array().unwrap().len(), 0);
    // выключатель по конкретному другу
    call(
        &app,
        Method::PUT,
        "/v1/me/friends/settings",
        B,
        Some(json!({"accept_shares": true})),
    )
    .await;
    call(
        &app,
        Method::PUT,
        &format!("/v1/me/friends/{link}/prefs"),
        B,
        Some(json!({"accept_shares": false})),
    )
    .await;
    let r2 = send(&app, A, link, t2).await;
    assert_eq!(
        (r2.status, r2.body["created"].as_bool()),
        (r1.status, r1.body["created"].as_bool()),
        "ответ отправителю одинаков"
    );
    assert_eq!(incoming(&app, B).await.as_array().unwrap().len(), 0);
    assert_eq!(
        app.count("select count(*) from friends.notices where kind = 'share_received'")
            .await,
        0,
        "уведомлений нет"
    );
}

#[sqlx::test]
async fn decline_is_idempotent_private_and_shares_expire(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    let t = title(&app, 30081).await;
    let id = send(&app, A, link, t).await.body["share_id"]
        .as_i64()
        .unwrap();
    // чужая (отправитель не получатель) и несуществующая рекомендация — один и тот же 404
    let foreign = call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/shares/{id}/decline"),
        A,
        None,
    )
    .await;
    let missing = call(
        &app,
        Method::POST,
        "/v1/me/friends/shares/99999/decline",
        B,
        None,
    )
    .await;
    assert_eq!(
        (foreign.status, missing.status),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
    for _ in 0..2 {
        assert_eq!(
            call(
                &app,
                Method::POST,
                &format!("/v1/me/friends/shares/{id}/decline"),
                B,
                None
            )
            .await
            .status,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(incoming(&app, B).await.as_array().unwrap().len(), 0);
    assert_eq!(
        app.events("friends.share_declined").await,
        1,
        "одно событие на действие"
    );
    // истечение
    let t2 = title(&app, 30082).await;
    let id2 = send(&app, A, link, t2).await.body["share_id"]
        .as_i64()
        .unwrap();
    sqlx::query("update friends.shares set expires_at = now() - interval '1 minute' where id = $1")
        .bind(id2)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        incoming(&app, B).await.as_array().unwrap().len(),
        0,
        "истёкшая не показывается"
    );
    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("/v1/me/friends/shares/{id2}/accept"),
            B,
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        anime_api::services::friends::shares::expire_due(&app.pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        app.count("select count(*) from friends.shares where state = 'expired'")
            .await,
        1
    );
}

// ---------- M3: чтение дневника и истории друга ----------

const D: i64 = 7004;
const E: i64 = 7005;

async fn owner_entries(app: &TestApp, owner: i64) -> (i64, i64) {
    let t1 = title(app, 31001).await;
    let t2 = title(app, 31002).await;
    for (t, status) in [(t1, "watching"), (t2, "completed")] {
        let r = call(
            app,
            Method::POST,
            "/v1/me/diary/entries",
            owner,
            Some(json!({"title_id": t, "status": status})),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    for (t, body) in [
        (
            t1,
            json!({"progress": 3, "rating": 9, "note": "секретная заметка о первой серии"}),
        ),
        (t2, json!({"rating": 7})),
    ] {
        let r = call(
            app,
            Method::PATCH,
            &format!("/v1/me/diary/entries/{t}"),
            owner,
            Some(body),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    (t1, t2)
}

async fn set_level(app: &TestApp, owner: i64, link: i64, level: &str) {
    let r = call(
        app,
        Method::PUT,
        &format!("/v1/me/friends/{link}/prefs"),
        owner,
        Some(json!({"level": level})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

async fn diary_of(app: &TestApp, viewer: i64, link: i64, q: &str) -> Resp {
    call(
        app,
        Method::GET,
        &format!("/v1/me/friends/{link}/diary{q}"),
        viewer,
        None,
    )
    .await
}

async fn history_of(app: &TestApp, viewer: i64, link: i64) -> Resp {
    call(
        app,
        Method::GET,
        &format!("/v1/me/friends/{link}/history"),
        viewer,
        None,
    )
    .await
}

#[sqlx::test]
async fn the_privacy_matrix_every_level_shows_exactly_what_it_should(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    owner_entries(&app, A).await;
    let secrets = ["секретная заметка", "note", "7001", "7002", "username"];
    for (level, items, ratings, events) in [
        ("none", 0, false, 0usize),
        ("list", 2, false, 0),
        ("ratings", 2, true, 0),
        ("history", 2, true, 1),
    ] {
        set_level(&app, A, link, level).await;
        let d = diary_of(&app, B, link, "").await;
        assert_eq!(d.status, StatusCode::OK, "{level}: {:?}", d.body);
        assert_eq!(d.body["access"].as_str(), Some(level));
        assert_eq!(
            d.body["items"].as_array().unwrap().len(),
            items,
            "{level}: {}",
            d.body
        );
        let keys: Vec<&String> = d.body.as_object().unwrap().keys().collect();
        assert!(
            keys.len() == 4,
            "{level}: только access, items, next_cursor и counts (вкладки): {keys:?}"
        );
        for item in d.body["items"].as_array().unwrap() {
            assert_eq!(item.get("rating").is_some(), ratings, "{level}: {item}");
        }
        let h = history_of(&app, B, link).await;
        assert_eq!(h.status, StatusCode::OK);
        assert_eq!(h.body["access"].as_str(), Some(level));
        assert_eq!(
            !h.body["items"].as_array().unwrap().is_empty(),
            events > 0,
            "{level}: {}",
            h.body
        );
        for text in [d.body.to_string(), h.body.to_string()] {
            for s in secrets {
                // номер — целым числом: те же цифры бывают в микросекундах времени
                let leaked = match s.parse::<i64>() {
                    Ok(_) => text.split(|c: char| !c.is_alphanumeric()).any(|w| w == s),
                    Err(_) => text.to_lowercase().contains(&s.to_lowercase()),
                };
                assert!(!leaked, "{level}: «{s}» в ответе: {text}");
            }
        }
    }
    // лента: только разрешённые виды событий и поля
    let h = history_of(&app, B, link).await;
    for e in h.body["items"].as_array().unwrap() {
        assert!(
            ["added", "status", "progress", "rating"].contains(&e["kind"].as_str().unwrap()),
            "{e}"
        );
        for k in e["data"].as_object().unwrap().keys() {
            assert!(
                ["status", "progress", "from", "to"].contains(&k.as_str()),
                "{e}"
            );
        }
    }
}

#[sqlx::test]
async fn strangers_blocked_and_former_friends_see_nothing_and_cannot_tell_why(pool: PgPool) {
    let app = setup(pool).await;
    app.user_id(D).await;
    app.user_id(E).await;
    let link_f = befriend(&app, A, B).await; // друг
    let link_x = befriend(&app, A, D).await; // потом блокировка
    let link_e = befriend(&app, A, E).await; // потом удаление
    owner_entries(&app, A).await;
    for l in [link_f, link_x, link_e] {
        set_level(&app, A, l, "history").await;
    }
    call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/{link_x}/block"),
        A,
        None,
    )
    .await;
    call(
        &app,
        Method::DELETE,
        &format!("/v1/me/friends/{link_e}"),
        E,
        None,
    )
    .await;
    let nonexistent = diary_of(&app, C, 99999, "").await;
    assert_eq!(nonexistent.status, StatusCode::NOT_FOUND);
    // посторонний (C) по чужим связям, заблокированный (D) и бывший друг (E) по своим бывшим связям
    for (who, l) in [
        (C, link_f),
        (C, link_x),
        (D, link_x),
        (E, link_e),
        (D, link_f),
        (E, link_f),
    ] {
        for r in [
            diary_of(&app, who, l, "").await,
            history_of(&app, who, l).await,
        ] {
            assert_eq!(r.status, StatusCode::NOT_FOUND, "{who}/{l}: {:?}", r.body);
            assert_eq!(
                r.body["detail"], nonexistent.body["detail"],
                "причина неразличима: {who}/{l}"
            );
            assert_eq!(r.body["code"], nonexistent.body["code"]);
        }
    }
    // а у настоящего друга всё работает
    assert_eq!(diary_of(&app, B, link_f, "").await.status, StatusCode::OK);
}

#[sqlx::test]
async fn revoking_takes_effect_at_once_and_the_old_public_flag_widens_nothing(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    owner_entries(&app, A).await;
    set_level(&app, A, link, "ratings").await;
    assert_eq!(
        diary_of(&app, B, link, "").await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    set_level(&app, A, link, "none").await;
    let r = diary_of(&app, B, link, "").await;
    assert_eq!(
        (
            r.body["access"].as_str(),
            r.body["items"].as_array().unwrap().len()
        ),
        (Some("none"), 0),
        "отзыв сразу: {}",
        r.body
    );
    // прежний флаг публичности списка ничего не открывает
    let a_id = app.user_id(A).await;
    sqlx::query("insert into diary.settings (user_id, list_public) values ($1, true) on conflict (user_id) do update set list_public = true").bind(a_id).execute(&app.pool).await.unwrap();
    assert_eq!(
        diary_of(&app, B, link, "").await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        0,
        "list_public не расширяет доступ"
    );
    assert_eq!(
        diary_of(&app, C, link, "").await.status,
        StatusCode::NOT_FOUND
    );
}

/// Вкладки дневника друга считаются по всем его записям, а не по текущему фильтру; при закрытом дневнике счётчиков нет.
#[sqlx::test]
async fn the_friend_diary_reports_tab_counts_independent_of_the_status_filter(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    owner_entries(&app, A).await; // одна «смотрю», одна «просмотрено»
    let closed = diary_of(&app, B, link, "").await;
    assert_eq!(closed.body["counts"]["watching"], 0, "{:?}", closed.body);
    set_level(&app, A, link, "list").await;
    for q in ["", "?status=watching"] {
        let r = diary_of(&app, B, link, q).await;
        let c = &r.body["counts"];
        assert_eq!(
            (
                c["watching"].as_i64(),
                c["completed"].as_i64(),
                c["planned"].as_i64()
            ),
            (Some(1), Some(1), Some(0)),
            "{q}: {:?}",
            r.body
        );
    }
}

#[sqlx::test]
async fn adult_titles_disappear_from_a_friends_diary_and_pages_are_complete(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    let (_, t2) = owner_entries(&app, A).await;
    set_level(&app, A, link, "list").await;
    // постранично по одной записи: все записи ровно по разу
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..5 {
        let q = match &cursor {
            Some(c) => format!("?limit=1&cursor={c}"),
            None => "?limit=1".to_string(),
        };
        let r = diary_of(&app, B, link, &q).await;
        for i in r.body["items"].as_array().unwrap() {
            seen.push(i["title"]["id"].as_i64().unwrap());
        }
        cursor = r.body["next_cursor"].as_str().map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 2, "{seen:?}");
    for bad in ["?limit=0", "?limit=31", "?cursor=%25%25"] {
        assert_eq!(
            diary_of(&app, B, link, bad).await.status,
            StatusCode::BAD_REQUEST,
            "{bad}"
        );
    }
    // тайтл стал хентаем — друг его больше не видит
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(t2)
        .execute(&app.pool)
        .await
        .unwrap();
    let r = diary_of(&app, B, link, "").await;
    let ids: Vec<i64> = r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"]["id"].as_i64().unwrap())
        .collect();
    assert!(!ids.contains(&t2) && ids.len() == 1, "{ids:?}");
    // и в ленте
    set_level(&app, A, link, "history").await;
    let h = history_of(&app, B, link).await;
    assert!(
        h.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["title"]["id"].as_i64() != Some(t2)),
        "{}",
        h.body
    );
}

// ---------- Уведомления друзей (воркер) ----------

async fn bot(app: &TestApp, tg: i64, chat: Option<i64>, status: &str) -> i64 {
    let uid = app.user_id(tg).await;
    sqlx::query("insert into hub.user_bots (user_id, bot_code, chat_id, status) values ($1, 'diary', $2, $3) on conflict (user_id, bot_code) do update set chat_id = $2, status = $3")
        .bind(uid).bind(chat).bind(status).execute(&app.pool).await.unwrap();
    sqlx::query("update hub.users set timezone = 'UTC' where id = $1")
        .bind(uid)
        .execute(&app.pool)
        .await
        .unwrap();
    uid
}

async fn work(app: &TestApp) {
    anime_api::jobs::friends::run(&app.pool, 100).await.unwrap();
}

async fn friend_notices(app: &TestApp) -> Vec<Value> {
    sqlx::query_scalar(
        "select payload->'data' from hub.outbox where topic = 'diary.friend_notice' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn notice_state(app: &TestApp, kind: &str) -> (String, Option<String>) {
    sqlx::query_as("select state, skip_reason from friends.notices where kind = $1")
        .bind(kind)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn the_inviter_is_told_once_that_the_invite_was_accepted_with_the_friends_name_only(
    pool: PgPool,
) {
    let app = setup(pool).await;
    bot(&app, A, Some(9001), "active").await;
    bot(&app, B, Some(9002), "active").await;
    befriend(&app, A, B).await;
    work(&app).await;
    work(&app).await;
    let n = friend_notices(&app).await;
    assert_eq!(n.len(), 1, "{n:?}");
    assert_eq!(n[0]["kind"], "invite_accepted");
    assert_eq!(n[0]["friend"], "Боря");
    assert_eq!(n[0]["chat_id"], 9001, "адресат — пригласивший");
    let text = n[0].to_string();
    for s in ["7001", "7002", "9002"] {
        assert!(!text.contains(s), "{s}: {text}");
    }
    assert_eq!(notice_state(&app, "invite_accepted").await.0, "sent");
}

#[sqlx::test]
async fn a_share_notice_carries_the_sender_name_and_title_and_respects_hub_settings(pool: PgPool) {
    let app = setup(pool).await;
    let b = bot(&app, B, Some(9002), "active").await;
    let link = befriend(&app, A, B).await;
    let t = title(&app, 41001).await;
    assert_eq!(send(&app, A, link, t).await.status, StatusCode::CREATED);
    // общий выключатель уведомлений хаба
    sqlx::query("insert into hub.user_settings (user_id, notifications_enabled) values ($1, false) on conflict (user_id) do update set notifications_enabled = false")
        .bind(b).execute(&app.pool).await.unwrap();
    work(&app).await;
    assert!(
        friend_notices(&app)
            .await
            .iter()
            .all(|n| n["kind"] != "share_received")
    );
    assert_eq!(
        notice_state(&app, "share_received").await,
        ("skipped".into(), Some("notifications_disabled".into()))
    );
    // с включённым — приходит; название и имя, без текста и идентификаторов
    let t2 = title(&app, 41002).await;
    sqlx::query("update hub.user_settings set notifications_enabled = true where user_id = $1")
        .bind(b)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(send(&app, A, link, t2).await.status, StatusCode::CREATED);
    work(&app).await;
    let n: Vec<Value> = friend_notices(&app)
        .await
        .into_iter()
        .filter(|n| n["kind"] == "share_received")
        .collect();
    assert_eq!(n.len(), 1, "{n:?}");
    assert_eq!(
        (n[0]["friend"].as_str(), n[0]["title"].as_str()),
        (Some("Аня"), Some("Шоу 41002"))
    );
    assert_eq!(n[0]["chat_id"], 9002);
    work(&app).await;
    assert_eq!(
        friend_notices(&app)
            .await
            .iter()
            .filter(|n| n["kind"] == "share_received")
            .count(),
        1,
        "повторный прогон не дублирует"
    );
}

#[sqlx::test]
async fn a_blocked_or_missing_bot_gets_nothing_and_a_quiet_hour_only_postpones(pool: PgPool) {
    let app = setup(pool).await;
    let b = bot(&app, B, Some(9002), "blocked").await;
    let link = befriend(&app, A, B).await;
    let t = title(&app, 41003).await;
    send(&app, A, link, t).await;
    work(&app).await;
    assert_eq!(
        notice_state(&app, "share_received").await,
        ("skipped".into(), Some("bot_unavailable".into()))
    );
    // другой получатель: тихие часы охватывают «сейчас» — строка остаётся ожидающей и уходит после их окончания
    let c = bot(&app, C, Some(9003), "active").await;
    let link_c = befriend(&app, A, C).await;
    let t2 = title(&app, 41004).await;
    send(&app, A, link_c, t2).await;
    sqlx::query("insert into hub.user_settings (user_id, quiet_from, quiet_to) values ($1, (now() at time zone 'UTC' - interval '1 hour')::time, (now() at time zone 'UTC' + interval '1 hour')::time) on conflict (user_id) do update set quiet_from = excluded.quiet_from, quiet_to = excluded.quiet_to")
        .bind(c).execute(&app.pool).await.unwrap();
    work(&app).await;
    let pending: i64 = sqlx::query_scalar("select count(*) from friends.notices where user_id = $1 and kind = 'share_received' and state = 'pending'")
        .bind(c).fetch_one(&app.pool).await.unwrap();
    assert_eq!(pending, 1, "в тихие часы не шлём, но и не теряем");
    assert!(
        friend_notices(&app)
            .await
            .iter()
            .all(|n| n["chat_id"] != 9003)
    );
    sqlx::query("update hub.user_settings set quiet_from = '03:00', quiet_to = '03:01' where user_id = $1 and (now() at time zone 'UTC')::time not between '03:00' and '03:01'")
        .bind(c).execute(&app.pool).await.unwrap();
    work(&app).await;
    assert_eq!(
        friend_notices(&app)
            .await
            .iter()
            .filter(|n| n["chat_id"] == 9003)
            .count(),
        1
    );
    let _ = b;
}

#[sqlx::test]
async fn notices_are_dropped_when_the_subject_is_gone_or_too_old(pool: PgPool) {
    let app = setup(pool).await;
    bot(&app, B, Some(9002), "active").await;
    let link = befriend(&app, A, B).await;
    let t = title(&app, 41005).await;
    send(&app, A, link, t).await;
    // получатель уже ответил до рассылки — напоминать не о чем
    let sid = incoming(&app, B).await[0]["id"].as_i64().unwrap();
    call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/shares/{sid}/decline"),
        B,
        None,
    )
    .await;
    work(&app).await;
    assert_eq!(
        notice_state(&app, "share_received").await,
        ("skipped".into(), Some("not_relevant".into()))
    );
    assert!(
        friend_notices(&app)
            .await
            .iter()
            .all(|n| n["kind"] != "share_received")
    );
    // старое уведомление не отправляется
    let t2 = title(&app, 41006).await;
    send(&app, A, link, t2).await;
    sqlx::query(
        "update friends.notices set created_at = now() - interval '8 days' where state = 'pending'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    work(&app).await;
    let reasons: Vec<Option<String>> = sqlx::query_scalar(
        "select skip_reason from friends.notices where kind = 'share_received' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        reasons.last().unwrap().as_deref(),
        Some("stale"),
        "{reasons:?}"
    );
    // блокировка до рассылки гасит уведомление пригласившего
    bot(&app, C, Some(9003), "active").await;
    let link_c = befriend(&app, A, C).await;
    call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/{link_c}/block"),
        A,
        None,
    )
    .await;
    work(&app).await;
    assert!(
        friend_notices(&app)
            .await
            .iter()
            .all(|n| n["friend"] != "Вика")
    );
}

#[sqlx::test]
async fn unanswered_shares_expire_and_the_expiry_is_silent(pool: PgPool) {
    let app = setup(pool).await;
    bot(&app, B, Some(9002), "active").await;
    let link = befriend(&app, A, B).await;
    let t = title(&app, 41007).await;
    send(&app, A, link, t).await;
    sqlx::query("update friends.shares set expires_at = now() - interval '1 minute'")
        .execute(&app.pool)
        .await
        .unwrap();
    work(&app).await;
    let st: String = sqlx::query_scalar("select state from friends.shares")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(st, "expired");
    assert_eq!(incoming(&app, B).await.as_array().unwrap().len(), 0);
}

// ---------- общий уровень показа и самолечение имён ----------

async fn put_default_level(app: &TestApp, owner: i64, level: &str) {
    let r = call(
        app,
        Method::PUT,
        "/v1/me/friends/settings",
        owner,
        Some(json!({"accept_shares": true, "default_level": level})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["default_level"].as_str(), Some(level));
}

async fn access_of(app: &TestApp, viewer: i64, link: i64) -> Option<String> {
    diary_of(app, viewer, link, "").await.body["access"]
        .as_str()
        .map(str::to_string)
}

/// Общий уровень действует на всех друзей без личной настройки (и на новых), личная настройка всегда выше общей, `inherit` её снимает.
#[sqlx::test]
async fn a_personal_level_beats_the_global_one_and_inherit_hands_control_back(pool: PgPool) {
    let app = setup(pool).await;
    let to_b = befriend(&app, A, B).await;
    let to_c = befriend(&app, A, C).await;
    // по умолчанию всё закрыто, настроек нет
    assert_eq!(access_of(&app, B, to_b).await.as_deref(), Some("none"));
    let s = call(&app, Method::GET, "/v1/me/friends/settings", A, None).await;
    assert_eq!(s.body["default_level"].as_str(), Some("none"));

    // общий уровень открывает всем друзьям сразу, без личных настроек
    put_default_level(&app, A, "list").await;
    assert_eq!(access_of(&app, B, to_b).await.as_deref(), Some("list"));
    assert_eq!(access_of(&app, C, to_c).await.as_deref(), Some("list"));
    let item = &friends(&app, A).await["items"][0];
    assert_eq!(
        (item["i_show"].as_str(), item["i_show_custom"].as_bool()),
        (Some("list"), Some(false))
    );
    // и в списке у друга видно, что ему открыто
    let theirs = friends(&app, B).await["items"][0]["they_show"].clone();
    assert_eq!(theirs.as_str(), Some("list"));

    // личная настройка выше общей — и когда она уже, и когда шире; смена общего её не трогает
    set_level(&app, A, to_b, "none").await;
    assert_eq!(access_of(&app, B, to_b).await.as_deref(), Some("none"));
    put_default_level(&app, A, "history").await;
    assert_eq!(access_of(&app, B, to_b).await.as_deref(), Some("none"));
    assert_eq!(access_of(&app, C, to_c).await.as_deref(), Some("history"));
    set_level(&app, A, to_c, "ratings").await;
    put_default_level(&app, A, "none").await;
    assert_eq!(access_of(&app, C, to_c).await.as_deref(), Some("ratings"));
    let got = call(
        &app,
        Method::GET,
        &format!("/v1/me/friends/{to_c}"),
        A,
        None,
    )
    .await;
    assert_eq!(
        (
            got.body["i_show"].as_str(),
            got.body["i_show_custom"].as_bool()
        ),
        (Some("ratings"), Some(true))
    );

    // inherit снимает личную настройку: снова действует общий уровень
    put_default_level(&app, A, "list").await;
    let r = call(
        &app,
        Method::PUT,
        &format!("/v1/me/friends/{to_b}/prefs"),
        A,
        Some(json!({"level": "inherit"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (r.body["i_show"].as_str(), r.body["i_show_custom"].as_bool()),
        (Some("list"), Some(false))
    );
    assert_eq!(access_of(&app, B, to_b).await.as_deref(), Some("list"));

    // смена только приёма рекомендаций не превращает наследование в личное «никому»
    let r = call(
        &app,
        Method::PUT,
        &format!("/v1/me/friends/{to_b}/prefs"),
        A,
        Some(json!({"accept_shares": false})),
    )
    .await;
    assert_eq!(r.body["i_show_custom"].as_bool(), Some(false), "{}", r.body);
    assert_eq!(access_of(&app, B, to_b).await.as_deref(), Some("list"));

    // новый друг получает общий уровень сразу, а смена общего без поля default_level его не сбрасывает
    let d = 7004;
    app.user_id(d).await;
    let to_d = befriend(&app, A, d).await;
    assert_eq!(access_of(&app, d, to_d).await.as_deref(), Some("list"));
    let r = call(
        &app,
        Method::PUT,
        "/v1/me/friends/settings",
        A,
        Some(json!({"alias": "Анька", "accept_shares": true})),
    )
    .await;
    assert_eq!(r.body["default_level"].as_str(), Some("list"));
}

/// Общий уровень одного человека не открывает дневник другого и не работает после разрыва дружбы или блокировки.
#[sqlx::test]
async fn the_global_level_widens_nothing_for_strangers_removed_or_blocked_friends(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    put_default_level(&app, A, "history").await;
    assert_eq!(access_of(&app, B, link).await.as_deref(), Some("history"));
    assert_eq!(
        diary_of(&app, C, link, "").await.status,
        StatusCode::NOT_FOUND,
        "чужой не видит"
    );
    call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/{link}/block"),
        A,
        None,
    )
    .await;
    assert_eq!(
        diary_of(&app, B, link, "").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn the_bot_heals_unnamed_friends_but_never_overwrites_a_name_or_fills_a_stranger(
    pool: PgPool,
) {
    let app = TestApp::new(pool).await;
    for tg in [A, B, C] {
        app.user_id(tg).await;
    }
    befriend(&app, A, B).await;
    let r = call(&app, Method::GET, "/v1/me/friends/unnamed", A, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["items"], json!([{"telegram_id": B}]));

    // чужой (не друг) и сам вызывающий не принимаются, пустое имя пропускается
    let r = call(
        &app,
        Method::POST,
        "/v1/me/friends/names",
        A,
        Some(json!({"items": [
            {"telegram_id": C, "name": "Чужая"},
            {"telegram_id": A, "name": "Сам"},
            {"telegram_id": B, "name": "   "},
        ]})),
    )
    .await;
    assert_eq!(r.body["saved"].as_i64(), Some(0), "{}", r.body);
    assert_eq!(
        friends(&app, A).await["items"][0]["name"].as_str(),
        Some("Без имени")
    );

    // имя друга записывается (управляющие символы убираются) и друг перестаёт быть безымянным
    let r = call(
        &app,
        Method::POST,
        "/v1/me/friends/names",
        A,
        Some(json!({"items": [{"telegram_id": B, "name": " Борис\u{0}\u{7} Иванов "}]})),
    )
    .await;
    assert_eq!(r.body["saved"].as_i64(), Some(1), "{}", r.body);
    assert_eq!(
        friends(&app, A).await["items"][0]["name"].as_str(),
        Some("Борис Иванов")
    );
    let r = call(&app, Method::GET, "/v1/me/friends/unnamed", A, None).await;
    assert_eq!(r.body["items"], json!([]));

    // известное имя не перезаписывается: ни повтором, ни именем «из Telegram», пришедшим от другого друга
    let r = call(
        &app,
        Method::POST,
        "/v1/me/friends/names",
        A,
        Some(json!({"items": [{"telegram_id": B, "name": "Взломщик"}]})),
    )
    .await;
    assert_eq!(r.body["saved"].as_i64(), Some(0));
    assert_eq!(
        friends(&app, A).await["items"][0]["name"].as_str(),
        Some("Борис Иванов")
    );

    // друг с alias не считается безымянным
    befriend(&app, A, C).await;
    call(
        &app,
        Method::PUT,
        "/v1/me/friends/settings",
        C,
        Some(json!({"alias": "Вика", "accept_shares": true})),
    )
    .await;
    let r = call(&app, Method::GET, "/v1/me/friends/unnamed", A, None).await;
    assert_eq!(r.body["items"], json!([]));
}

#[sqlx::test]
async fn friends_by_title_show_only_what_each_friend_opened_and_never_the_closed_or_blocked(
    pool: PgPool,
) {
    let app = TestApp::new(pool).await;
    let t = title(&app, 71).await;
    let (open, ratings, closed, blocked) = (A + 10, A + 11, A + 12, A + 13);
    let mut links = Vec::new();
    for friend in [open, ratings, closed, blocked] {
        links.push(befriend(&app, A, friend).await);
        let r = call(
            &app,
            Method::POST,
            "/v1/me/diary/entries",
            friend,
            Some(json!({"title_id": t, "status": "watching", "progress": 3, "rating": 8})),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    set_level(&app, open, links[0], "list").await;
    set_level(&app, ratings, links[1], "ratings").await;
    set_level(&app, closed, links[2], "none").await;
    let b = call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/{}/block", links[3]),
        A,
        None,
    )
    .await;
    assert!(b.status.is_success(), "{:?}", b.body);

    let r = call(
        &app,
        Method::GET,
        &format!("/v1/me/friends/by-title/{t}"),
        A,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let items = r.body["items"].as_array().unwrap();
    assert_eq!(
        items.len(),
        2,
        "closed and blocked friends are absent: {:?}",
        r.body
    );
    let by_link = |link: i64| items.iter().find(|i| i["link_id"] == link).unwrap();
    // уровень list: статус и серия, оценки нет
    assert_eq!(by_link(links[0])["status"], "watching");
    assert_eq!(by_link(links[0])["progress"], 3);
    assert!(by_link(links[0]).get("rating").is_none());
    // уровень ratings: оценка видна
    assert_eq!(by_link(links[1])["rating"], 8);
    // у чужого тайтла друзей нет
    let none = call(&app, Method::GET, "/v1/me/friends/by-title/999999", A, None).await;
    assert_eq!(none.body["items"].as_array().unwrap().len(), 0);
}
