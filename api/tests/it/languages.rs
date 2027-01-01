//! Язык каталога (`docs/i18n-design.md`): у кого язык не русский, тот не видит русских названий, описаний и жанров ни в одном списке.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::catalog::franchise_link;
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

/// Названия по страницам списка `path` (по одной записи на страницу): порядок и курсор проверяются вместе.
async fn names_page_by_page(app: &TestApp, path: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut next = String::new();
    loop {
        let body = get(app, &format!("{path}?sort=name&limit=1{next}")).await;
        for item in body["items"].as_array().unwrap() {
            let name = [
                &item["title"]["name"],
                &item["entry"]["title"]["name"],
                &item["franchise"]["name"],
            ]
            .into_iter()
            .find_map(Value::as_str);
            names.push(name.unwrap().to_string());
        }
        match body["next_cursor"].as_str() {
            Some(c) => next = format!("&cursor={c}"),
            None => return names,
        }
        assert!(names.len() < 10, "курсор не двигается: {names:?}");
    }
}

#[sqlx::test]
async fn the_diary_is_sorted_by_the_names_the_person_sees(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    // порядок по-русски и по-английски противоположный; у «Бэ» перевода нет — видно оригинал
    let mut titles = Vec::new();
    for (id, orig, ru, en) in [
        (1, "Zeta", "Аа", Some("Yankee")),
        (2, "Mike", "Бэ", None),
        (3, "Omega", "Вэ", Some("Alpha")),
        (4, "Sigma", "Гэ", Some("Bravo")),
        (5, "Tau", "Дэ", Some("Zulu")),
    ] {
        let t = app.seed(&Fixture::new(id, orig, ru, "released")).await;
        if let Some(en) = en {
            sqlx::query("insert into catalog.title_texts (title_id, lang, name, source) values ($1, 'en', $2, 'kitsu')")
                .bind(t)
                .bind(en)
                .execute(&app.pool)
                .await
                .unwrap();
        }
        let r = app
            .post(
                "/v1/me/diary/entries",
                TOK_DIARY,
                USER,
                json!({"title_id": t, "status": "planned"}),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        titles.push(t);
    }
    // две франшизы: «Вэ» + «Гэ» и «Аа» + «Дэ»; название группы — у первого тайтла
    let mut tx = app.pool.begin().await.unwrap();
    for (key, pair) in [
        ("one", [titles[2], titles[3]]),
        ("two", [titles[0], titles[4]]),
    ] {
        franchise_link::link(&mut tx, "shikimori", key, &pair)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();

    for (lang, entries, grouped, chips) in [
        (
            "ru",
            vec!["Аа", "Бэ", "Вэ", "Гэ", "Дэ"],
            vec!["Аа", "Бэ", "Вэ"],
            vec!["Аа", "Вэ"],
        ),
        (
            "en",
            vec!["Alpha", "Bravo", "Mike", "Yankee", "Zulu"],
            vec!["Alpha", "Mike", "Yankee"],
            vec!["Alpha", "Yankee"],
        ),
    ] {
        language(&app, lang).await;
        assert_eq!(
            names_page_by_page(&app, "/v1/me/diary/entries").await,
            entries,
            "{lang}"
        );
        assert_eq!(
            names_page_by_page(&app, "/v1/me/diary/groups").await,
            grouped,
            "{lang}"
        );
        let body = get(&app, "/v1/me/diary/franchises").await;
        let names: Vec<&str> = body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, chips, "{lang}");
    }
}
