//! Приглашение маскота почитать мангу после последней серии (`docs/manga/anime-link.md`): когда зовёт, что меняет ответ и что считается прочитанным.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::{
    anime_manga::{Scene, USER, scene},
    common::{Resp, TOK_DIARY},
};
use anime_mascots::Mascot;
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Сцена, где манга и заметка о главах уже в каталоге.
async fn ready(pool: PgPool) -> Scene {
    let s = scene(pool).await;
    assert_eq!((s.fetch().await, s.notes().await), (1, 1));
    s
}

impl Scene {
    async fn post(&self, path: &str, body: Value) -> Resp {
        self.app.post(path, TOK_DIARY, USER, body).await
    }
    /// Досмотреть сезон до конца.
    async fn finish(&self, title: i64) {
        let r = self
            .post(
                "/v1/me/diary/entries",
                json!({"title_id": title, "status": "completed"}),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    async fn invite(&self, title: i64) -> Value {
        let path = format!("/v1/catalog/titles/{title}");
        self.app.get(&path, TOK_DIARY, USER).await.body["invite"].clone()
    }
    async fn answer(&self, title: i64, answer: &str) -> Resp {
        let path = format!("/v1/me/diary/manga-invites/{title}");
        self.post(&path, json!({"answer": answer})).await
    }
    async fn chapters_read(&self, period: &str) -> Value {
        let path = format!("/v1/me/diary/stats?period={period}&media=manga");
        self.app.get(&path, TOK_DIARY, USER).await.body["episodes"].clone()
    }
    async fn sql(&self, text: &'static str) {
        sqlx::query(text).execute(&self.app.pool).await.unwrap();
    }
}

#[sqlx::test]
async fn a_finished_season_brings_an_invitation_to_the_next_chapter(pool: PgPool) {
    let s = ready(pool).await;
    assert_eq!(s.invite(s.second).await, Value::Null, "ещё не смотрел");
    s.finish(s.second).await;
    let invite = s.invite(s.second).await;
    assert_eq!(
        (&invite["next"], &invite["from_start"]),
        (&json!(81.0), &json!(false))
    );
    let mascot = Mascot::today(chrono::Utc::now());
    assert_eq!(invite["mascot"], mascot.key());
    let line = invite["line"].as_str().unwrap();
    assert!(!line.contains('{'), "{line}");

    // соглашается: манга сразу на 80-й главе, но прочитанными эти главы не считаются
    let r = s.answer(s.second, "continue").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let entry = &r.body["entry"];
    assert_eq!(
        (
            &entry["status"],
            &entry["progress"],
            &entry["known_chapters"]
        ),
        (&json!("watching"), &json!(80), &json!(80))
    );
    assert_eq!(
        (&r.body["mascot"], &entry["advised_by"]),
        (&json!(mascot.key()), &json!(mascot.key()))
    );
    assert_eq!(
        (s.chapters_read("all").await, s.chapters_read("year").await),
        (json!(0), json!(0))
    );
    assert_eq!(
        s.invite(s.second).await,
        Value::Null,
        "манга уже в дневнике"
    );

    // следующая глава прочитана на самом деле
    let path = format!("/v1/me/diary/entries/{}", entry["title"]["id"]);
    let r = s
        .app
        .call(
            axum::http::Method::PATCH,
            &path,
            Some(TOK_DIARY),
            Some(USER),
            Some(json!({"progress": 81})),
        )
        .await;
    assert_eq!(
        (&r.body["progress"], &r.body["known_chapters"]),
        (&json!(81), &json!(80))
    );
    assert_eq!(
        (s.chapters_read("all").await, s.chapters_read("year").await),
        (json!(1), json!(1))
    );

    // оказалось, что и прежние читал
    for _ in 0..2 {
        let r = s.post(&format!("{path}/known-read"), json!({})).await;
        assert_eq!(
            (&r.body["progress"], &r.body["known_chapters"]),
            (&json!(81), &Value::Null)
        );
    }
    assert_eq!(
        (s.chapters_read("all").await, s.chapters_read("year").await),
        (json!(81), json!(81))
    );
}

#[sqlx::test]
async fn reading_from_the_start_and_going_back_forget_the_known_chapters(pool: PgPool) {
    let s = ready(pool).await;
    s.finish(s.second).await;
    let entry = s.answer(s.second, "start").await.body["entry"].clone();
    assert_eq!(
        (&entry["progress"], &entry["known_chapters"]),
        (&json!(0), &Value::Null)
    );

    // отменил: запись удалена, и приглашение снова на месте
    let path = format!("/v1/me/diary/entries/{}", entry["title"]["id"]);
    s.app.delete(&path, TOK_DIARY, USER).await;
    assert!(s.invite(s.second).await.is_object());
    s.answer(s.second, "continue").await;
    let r = s
        .app
        .call(
            axum::http::Method::PATCH,
            &path,
            Some(TOK_DIARY),
            Some(USER),
            Some(json!({"progress": 10})),
        )
        .await;
    assert_eq!(
        r.body["known_chapters"], 10,
        "вернулся к десятой: дальше читает сам"
    );
}

#[sqlx::test]
async fn not_now_is_remembered(pool: PgPool) {
    let s = ready(pool).await;
    s.finish(s.second).await;
    for _ in 0..2 {
        let r = s.answer(s.second, "later").await;
        assert_eq!((r.status, &r.body["entry"]), (StatusCode::OK, &Value::Null));
    }
    assert_eq!(s.invite(s.second).await, Value::Null);
    assert!(
        s.sources(s.second).await.is_array(),
        "обычная строка о манге остаётся"
    );
}

#[sqlx::test]
async fn nobody_calls_when_there_is_a_better_thing_to_do(pool: PgPool) {
    let s = ready(pool).await;
    // первый сезон досмотрен, но второй уже вышел
    s.finish(s.first).await;
    assert_eq!(s.invite(s.first).await, Value::Null);
    // концовка давно забылась
    s.finish(s.second).await;
    s.sql("update diary.entries set started_at = null, finished_at = now() - interval '15 days'")
        .await;
    assert_eq!(s.invite(s.second).await, Value::Null);
    s.sql("update diary.entries set finished_at = now()").await;
    assert!(s.invite(s.second).await.is_object());
    // аниме рассказало всё
    s.sql("update catalog.titles set release_status = 'released', chapters_total = 80 where media_type = 'manga'").await;
    assert_eq!(s.invite(s.second).await, Value::Null);
    // отвечать не на что
    assert_eq!(
        s.answer(999_999, "continue").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn the_mascot_who_advised_the_anime_calls_and_warns_about_changes(pool: PgPool) {
    let s = ready(pool).await;
    let uid = s.app.user_id(USER).await;
    let other = Mascot::ALL
        .into_iter()
        .find(|m| *m != Mascot::today(chrono::Utc::now()))
        .unwrap();
    sqlx::query("insert into diary.mascot_picks (user_id, title_id, mascot, recommended_at) values ($1, $2, $3, now() - interval '2 days')")
        .bind(uid)
        .bind(s.second)
        .bind(other.key())
        .execute(&s.app.pool)
        .await
        .unwrap();
    s.finish(s.second).await;
    s.sql("update diary.entries set started_at = now() - interval '1 day'")
        .await;
    s.sql("update catalog.anime_coverage set ends = 'Vol 9, Chap 80 (S2) Different throughout'")
        .await;
    let invite = s.invite(s.second).await;
    assert_eq!(
        (&invite["mascot"], &invite["from_start"]),
        (&json!(other.key()), &json!(true))
    );
    assert_eq!(invite["line"], other.character().reading.differs);
    // тот же маскот зовёт на языке профиля
    s.sql("update hub.users set language = 'en'").await;
    let english = s.invite(s.second).await;
    assert_eq!(english["line"], other.character().english.reading.differs);
    s.sql("update hub.users set language = 'ru'").await;

    // известен только том: зовёт читать с начала
    s.sql("update catalog.anime_coverage set ends = 'Vol 9 (S2)'")
        .await;
    let invite = s.invite(s.second).await;
    assert_eq!(
        (&invite["next"], &invite["from_start"]),
        (&Value::Null, &json!(true))
    );
    assert!(invite["line"].as_str().unwrap().contains('9'), "{invite}");
    let entry = s.answer(s.second, "continue").await.body["entry"].clone();
    assert_eq!(entry["progress"], 0, "главу не выдумываем");
}
