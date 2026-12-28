//! Язык каталога (`docs/i18n-design.md`): у кого язык не русский, тот не видит русских названий, описаний и жанров ни в одном списке.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 8401;

async fn get(app: &TestApp, path: &str) -> Value {
    let r = app.get(path, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
    r.body
}

async fn language(app: &TestApp, lang: &str) {
    let r = app
        .call(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(USER),
            Some(json!({"language": lang})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

/// Все экраны, где виден каталог: дневник, жанры, статистика, поиск, карточка.
async fn screens(app: &TestApp, title: i64) -> Vec<Value> {
    let mut all = Vec::new();
    for path in [
        "/v1/me/diary/entries".to_string(),
        "/v1/me/diary/facets".into(),
        "/v1/me/diary/stats".into(),
        "/v1/catalog/search?q=death".into(),
        format!("/v1/catalog/titles/{title}"),
    ] {
        all.push(get(app, &path).await);
    }
    all
}

fn has_russian(v: &Value) -> bool {
    v.to_string()
        .chars()
        .any(|c| ('а'..='я').contains(&c.to_lowercase().next().unwrap_or(c)))
}

#[sqlx::test]
async fn a_person_with_another_language_never_meets_russian_texts(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let title = app
        .seed(&Fixture::new(
            1535,
            "Desu Nooto",
            "Тетрадь смерти",
            "ongoing",
        ))
        .await;
    sqlx::query("update catalog.titles set description = 'Русское описание' where id = $1")
        .bind(title)
        .execute(&app.pool)
        .await
        .unwrap();
    let r = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            USER,
            json!({"title_id": title, "status": "watching"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    sqlx::query("insert into catalog.title_names (title_id, name, lang, kind) values ($1, 'Death Note', null, 'synonym') on conflict do nothing")
        .bind(title)
        .execute(&app.pool)
        .await
        .unwrap();

    let card = format!("/v1/catalog/titles/{title}");
    let russian = get(&app, &card).await["title"].take();
    assert_eq!(russian["name"], "Тетрадь смерти");
    assert_eq!(russian["description"], "Русское описание");

    // перевода ещё нет: оригинал латиницей и пустое описание, а не русский текст
    language(&app, "en").await;
    for body in screens(&app, title).await {
        assert!(!has_russian(&body), "{body}");
    }
    let bare = get(&app, &card).await["title"].take();
    assert_eq!(bare["name"], "Desu Nooto");
    assert_eq!(bare["description"], Value::Null);
    assert_eq!(bare["genres"], json!(["Action"]));

    // перевод появился: он виден вместе с автором, русского по-прежнему нет
    sqlx::query("insert into catalog.title_texts (title_id, lang, name, description, credit, source) values ($1, 'en', 'Death Note', 'A shinigami.', 'Viz', 'kitsu')")
        .bind(title)
        .execute(&app.pool)
        .await
        .unwrap();
    let full = get(&app, &card).await["title"].take();
    assert_eq!(full["name"], "Death Note");
    assert_eq!(full["description"], "A shinigami.");
    assert_eq!(full["description_credit"], "Viz");
    let all = screens(&app, title).await;
    for (i, body) in all.iter().enumerate() {
        assert!(!has_russian(body), "{body}");
        // названия нет только у жанров и статистики
        assert_eq!(
            body.to_string().contains("Death Note"),
            ![1, 2].contains(&i)
        );
    }

    // вернули русский — всё как было
    language(&app, "ru").await;
    let back = get(&app, &card).await["title"].take();
    assert_eq!(back["name"], "Тетрадь смерти");
    assert_eq!(back["description"], "Русское описание");
    assert!(back.get("description_credit").is_none());
}
