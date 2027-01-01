//! Слияние двух аккаунтов одного человека (`docs/logins.md`): что остаётся, что переезжает и когда отказываем.

use anime_api::services::merge;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    common::*,
    oauth_login::{
        MARK, get, google_is, google_login, link_google, me, providers_of, rig, telegram,
        telegram_login,
    },
    web_login::{assert_rejected, cookie_token},
};

const MERGE: &str = "/v1/auth/merge";

async fn confirm(app: &TestApp, session: &str) -> Resp {
    let cookie = format!("__Host-session={session}");
    app.web(Method::POST, MERGE, Some(&cookie), &[MARK], None)
        .await
}

async fn id_of(app: &TestApp, session: &str) -> i64 {
    me(app, session).await["user_id"].as_i64().unwrap()
}

async fn title(app: &TestApp, name: &str) -> i64 {
    sqlx::query_scalar(
        "insert into catalog.titles (name_orig, release_status, synced_at, episodes_total) values ($1, 'released', now(), 12) returning id",
    )
    .bind(name)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

/// Запись, её событие и место в лимите, как после обычного добавления; изменена месяц назад.
async fn watched(app: &TestApp, user: i64, title: i64, progress: i32, rating: Option<i16>) {
    for sql in [
        "insert into diary.entries (user_id, title_id, status, progress, rating, updated_at)
         values ($1, $2, 'watching', $3, $4, now() - interval '30 days')",
        "insert into diary.events (user_id, title_id, kind, payload) select $1, $2, 'progress', jsonb_build_object('to', $3, 'r', $4)",
        "insert into billing.usage_counters as c (user_id, feature_key, period_start, used)
         select $1, f.key, billing.current_period_start(f.period, 'UTC'), 1 from billing.features f
         where f.key = 'diary.max_entries' and $2::bigint + $3::int + coalesce($4::smallint, 0) is not null
         on conflict (user_id, feature_key, period_start) do update set used = c.used + 1",
    ] {
        sqlx::query(sql)
            .bind(user)
            .bind(title)
            .bind(progress)
            .bind(rating)
            .execute(&app.pool)
            .await
            .unwrap();
    }
}

async fn run(app: &TestApp, sql: &'static str, ids: &[i64]) {
    let mut q = sqlx::query(sql);
    for id in ids {
        q = q.bind(id);
    }
    q.execute(&app.pool).await.unwrap();
}

async fn number(app: &TestApp, sql: &'static str, ids: &[i64]) -> i64 {
    let mut q = sqlx::query_scalar(sql);
    for id in ids {
        q = q.bind(id);
    }
    q.fetch_one(&app.pool).await.unwrap()
}

/// Google-аккаунт привязывает Telegram, у которого уже есть свой дневник: остаётся Telegram-аккаунт, дневники сливаются.
#[sqlx::test(migrations = "./migrations")]
async fn two_diaries_become_one_in_the_telegram_account(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    let google = google_login(&app, &mock, "108").await;
    let tg_session = telegram_login(&app, 42).await;
    let (new, old) = (id_of(&app, &google).await, id_of(&app, &tg_session).await);
    let (ahead, behind) = (title(&app, "Ahead").await, title(&app, "Behind").await);
    let (only_new, only_old) = (title(&app, "New").await, title(&app, "Old").await);
    watched(&app, old, ahead, 3, Some(9)).await;
    watched(&app, new, ahead, 7, None).await;
    watched(&app, old, behind, 10, None).await;
    watched(&app, new, behind, 2, Some(5)).await;
    watched(&app, old, only_old, 1, None).await;
    watched(&app, new, only_new, 4, None).await;
    run(
        &app,
        "insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at)
               values ($1, 'pro', 'active', 'grant', now(), now() + interval '10 days')",
        &[new],
    )
    .await;

    let r = telegram(&app, "/v1/auth/telegram/link", 42, Some(&google)).await;
    assert_rejected(&r, "merge");
    let offer = get(&app, MERGE, &google).await;
    assert_eq!(offer.status, StatusCode::OK, "{:?}", offer.body);
    assert_eq!(offer.body["keep"]["logins"], json!(["telegram"]));
    assert_eq!(offer.body["join"]["logins"], json!(["google"]));
    assert_eq!(offer.body["keep"]["entries"], 3);
    assert_eq!(
        (&offer.body["join"]["entries"], &offer.body["shared"]),
        (&json!(3), &json!(2))
    );
    // пока не подтвердили, ничего не меняется; у второго аккаунта предложения нет
    assert_eq!(id_of(&app, &google).await, new);
    assert_rejected(&get(&app, MERGE, &tg_session).await, "state");

    let r = confirm(&app, &google).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let fresh = cookie_token(&r.headers, "__Host-session").unwrap();
    assert_eq!(id_of(&app, &fresh).await, old);
    assert_eq!(
        get(&app, "/v1/me", &google).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        id_of(&app, &tg_session).await,
        old,
        "вход с Telegram продолжает работать"
    );
    assert_eq!(providers_of(&app, &fresh).await.len(), 2);
    let again = google_login(&app, &mock, "108").await;
    assert_eq!(id_of(&app, &again).await, old);
    assert_eq!(app.plan_of(42).await, "pro");

    let rows: Vec<(i64, i32, Option<i16>, bool)> = sqlx::query_as(
        "select title_id, progress, rating, updated_at < now() - interval '1 day' from diary.entries where user_id = $1 order by title_id",
    )
    .bind(old)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        vec![
            (ahead, 7, Some(9), false),
            (behind, 10, Some(5), false),
            (only_new, 4, None, true),
            (only_old, 1, None, true),
        ]
    );
    // у общего тайтла одна история, в лимите он занимает одно место
    let events = "select count(*) from diary.events where user_id = $1";
    assert_eq!(number(&app, events, &[old]).await, 4);
    let used = "select used from billing.usage_counters where user_id = $1 and feature_key = 'diary.max_entries'";
    assert_eq!(number(&app, used, &[old]).await, 4);
    let gone = "select count(*) from hub.users where id = $1";
    assert_eq!(number(&app, gone, &[new]).await, 0);
    assert_rejected(&confirm(&app, &fresh).await, "state");
}

/// Из Telegram-аккаунта привязывают Google, через который раньше уже входили: вошедший остаётся в своём аккаунте.
#[sqlx::test(migrations = "./migrations")]
async fn the_signed_in_telegram_account_absorbs_the_other_one(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    let google = google_login(&app, &mock, "108").await;
    let tg_session = telegram_login(&app, 42).await;
    let (new, old) = (id_of(&app, &google).await, id_of(&app, &tg_session).await);
    let (common, foe, pal) = (
        app.user_id(50).await,
        app.user_id(51).await,
        app.user_id(52).await,
    );
    let link =
        "insert into friends.links (user_a, user_b) values (least($1, $2), greatest($1, $2))";
    for pair in [
        [old, common],
        [new, common],
        [new, foe],
        [new, pal],
        [old, new],
    ] {
        run(&app, link, &pair).await;
    }
    run(
        &app,
        "insert into friends.blocks (blocker_id, blocked_id) values ($1, $2)",
        &[old, foe],
    )
    .await;
    run(
        &app,
        "update hub.users set referred_by = $1 where id in ($2, $3)",
        &[new, old, pal],
    )
    .await;

    assert_rejected(&link_google(&app, &tg_session).await, "merge");
    let r = confirm(&app, &tg_session).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    assert_eq!(id_of(&app, &tg_session).await, old);
    assert_eq!(
        get(&app, "/v1/me", &google).await.status,
        StatusCode::UNAUTHORIZED
    );

    // общий друг один, заблокированный другом не стал
    let friends: Vec<i64> = sqlx::query_scalar(
        "select user_a + user_b - $1 from friends.links where $1 in (user_a, user_b) order by 1",
    )
    .bind(old)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(friends, vec![common, pal]);
    let invited = "select count(*) from hub.users where referred_by = $1 and id = $2";
    assert_eq!(number(&app, invited, &[old, pal]).await, 1);
    let audit =
        "select count(*) from hub.audit_log where action = 'user.merged' and entity_id = $1::text";
    assert_eq!(number(&app, audit, &[old]).await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn accounts_that_must_not_be_merged(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    // Telegram есть у обоих: их дневники ведут боты
    let first = telegram_login(&app, 42).await;
    google_is(&mock, "108");
    assert_eq!(
        link_google(&app, &first).await.status,
        StatusCode::NO_CONTENT
    );
    let second = telegram_login(&app, 43).await;
    assert_rejected(&link_google(&app, &second).await, "taken");
    assert_rejected(&get(&app, MERGE, &second).await, "state");

    // у обоих свой Google
    let lone = google_login(&app, &mock, "200").await;
    let r = telegram(&app, "/v1/auth/telegram/link", 42, Some(&lone)).await;
    assert_rejected(&r, "another");

    // импорт ещё пишет в исчезающий аккаунт
    let r = telegram(&app, "/v1/auth/telegram/link", 43, Some(&lone)).await;
    assert_rejected(&r, "merge");
    let id = id_of(&app, &lone).await;
    let import = "insert into diary.import_jobs (id, user_id, source, external_username, status)
                  values (gen_random_uuid(), $1, 'shikimori', 'x', 'running')";
    run(&app, import, &[id]).await;
    assert_rejected(&confirm(&app, &lone).await, "busy");
    run(
        &app,
        "update diary.import_jobs set status = 'done' where user_id = $1",
        &[id],
    )
    .await;

    // заблокированный не снимает блокировку слиянием
    let other = id_of(&app, &second).await;
    run(
        &app,
        "update hub.users set status = 'blocked' where id = $1",
        &[other],
    )
    .await;
    assert_rejected(&confirm(&app, &lone).await, "disabled");
    let r = app.web(Method::POST, MERGE, None, &[MARK], None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let cookie = format!("__Host-session={lone}");
    let r = app.web(Method::POST, MERGE, Some(&cookie), &[], None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_ne!(r.body, Value::Null);
}

/// Новая таблица со ссылкой на человека без правила слияния молча потеряла бы его данные.
#[sqlx::test(migrations = "./migrations")]
async fn every_reference_to_a_user_has_a_merge_rule(pool: PgPool) {
    let mut actual: Vec<(String, String)> = sqlx::query_as(
        "select c.conrelid::regclass::text, a.attname::text from pg_constraint c
         join pg_attribute a on a.attrelid = c.conrelid and a.attnum = any(c.conkey)
         where c.contype = 'f' and c.confrelid = 'hub.users'::regclass",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    // на человека ссылается через запись дневника
    actual.push(("diary.watch_links".into(), "user_id".into()));
    let mut known: Vec<(String, String)> = merge::known_references()
        .into_iter()
        .map(|(table, column)| (table.to_string(), column.to_string()))
        .collect();
    actual.sort();
    known.sort();
    assert_eq!(known, actual);
}
