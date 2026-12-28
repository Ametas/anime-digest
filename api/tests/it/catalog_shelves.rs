//! Открытые полки каталога: сезоны, жанры и разделы — JSON для сайта, HTML для поисковиков, ссылки с тайтла и карта сайта.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.
use super::editorial_rubrics::shelf;
use super::public_pages::get;
use crate::common::TestApp;
use axum::http::StatusCode;
use serde_json::Value;
use sqlx::PgPool;

const IP: &str = "198.51.100.9";

async fn json(app: &TestApp, path: &str) -> Value {
    let (status, _, body) = get(app, path, IP).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    serde_json::from_str(&body).unwrap()
}

fn slugs(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap();
    list.iter().map(|s| s["slug"].as_str().unwrap()).collect()
}

fn ids(shelf: &Value) -> Vec<i64> {
    let list = shelf["items"].as_array().unwrap();
    list.iter()
        .map(|i| i["title"]["id"].as_i64().unwrap())
        .collect()
}

/// Тринадцать драм осени 2025 и один хентай среди них.
async fn stand(db: PgPool) -> (TestApp, Vec<i64>) {
    let titles = shelf(&db, "slice_of_life", 100..114, 8.0, 1000).await;
    sqlx::query("update catalog.titles set aired_on = '2025-10-04', name_ru = 'Тайтл ' || id")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(titles[13])
        .execute(&db)
        .await
        .unwrap();
    let app = TestApp::with_vars(db, &[("SITE_PUBLIC_URL", "https://neksa.example")]).await;
    app.providers.config().manga.set(true);
    (app, titles)
}

#[sqlx::test]
async fn guests_browse_seasons_and_genres(db: PgPool) {
    let (app, t) = stand(db).await;
    // малоизвестный с десяткой не обгоняет любимцев; из франшизы — один тайтл; клип не считается; двое — конец декабря, это уже зима
    for (sql, id) in [
        (
            "update catalog.titles set score = 10, members = 1 where id = $1",
            t[0],
        ),
        (
            "update catalog.titles set score = 9, members = 90000 where id = $1",
            t[1],
        ),
        (
            "update catalog.titles set score = 8.9, members = 90000 where id = $1",
            t[2],
        ),
        (
            "update catalog.titles set kind = 'music' where id = $1",
            t[3],
        ),
        (
            "update catalog.titles set aired_on = '2025-12-28' where id = $1",
            t[4],
        ),
        (
            "update catalog.titles set kind = 'movie' where id = $1",
            t[5],
        ),
    ] {
        sqlx::query(sql).bind(id).execute(&app.pool).await.unwrap();
    }
    sqlx::query(
        "with f as (insert into catalog.franchises default values returning id)
         insert into catalog.franchise_titles (title_id, franchise_id) select unnest($1::bigint[]), id from f",
    )
    .bind(&t[1..3])
    .execute(&app.pool)
    .await
    .unwrap();

    let known = json(&app, "/v1/public/shelves?media=anime").await;
    assert_eq!(slugs(&known["seasons"]), ["fall-2025"], "зимой один тайтл");
    assert_eq!(slugs(&known["genres"]), ["slice-of-life"]);
    assert_eq!(known["genres"][0]["titles"], 12, "без хентая и клипа");

    let genre = json(&app, "/v1/public/shelf?address=anime/genre/slice-of-life").await;
    let list = ids(&genre);
    assert_eq!(list[0], t[1]);
    assert!(!list.contains(&t[2]), "вторая часть франшизы: {list:?}");
    assert!(!list.contains(&t[3]) && !list.contains(&t[13]));
    assert!(list.contains(&t[0]));
    assert_eq!((list.len(), &genre["total"]), (11, &12.into()));
    assert_eq!(genre["title"], "slice_of_life: лучшее аниме");

    let season = json(&app, "/v1/public/shelf?address=anime/season/fall-2025").await;
    assert_eq!(
        season["title"],
        "Аниме осени 2025: список сериалов и фильмов"
    );
    let intro = season["intro"].as_str().unwrap();
    assert!(
        intro.starts_with("Осень 2025: 11 премьер, из них 10 сериалов и 1 фильм."),
        "{intro}"
    );
    assert!(!ids(&season).contains(&t[4]));

    let root = json(&app, "/v1/public/shelf?address=anime").await;
    assert_eq!(
        (&root["kind"], &root["title"]),
        (&Value::Null, &"Каталог аниме".into())
    );
    for lost in [
        "anime/season/winter-2026",
        "anime/genre/nope",
        "manga/season/fall-2025",
        "anime/genre",
        "novel",
        "",
    ] {
        let path = format!("/v1/public/shelf?address={lost}");
        assert_eq!(
            get(&app, &path, IP).await.0,
            StatusCode::NOT_FOUND,
            "{lost}"
        );
        let page = format!("/v1/public/pages/shelf?address={lost}");
        assert_eq!(get(&app, &page, IP).await.2, "", "{lost}");
    }
}

#[sqlx::test]
async fn search_engines_get_shelves_as_text_and_titles_link_to_them(db: PgPool) {
    let (app, t) = stand(db).await;
    sqlx::query("update catalog.titles set name_ru = '<b>{{x}}</b>' where id = $1")
        .bind(t[12])
        .execute(&app.pool)
        .await
        .unwrap();
    let (_, _, html) = get(
        &app,
        "/v1/public/pages/shelf?address=anime/season/fall-2025",
        IP,
    )
    .await;
    let parts: Vec<&str> = html.split("<!--body-->").collect();
    let [head, body, schema] = parts[..] else {
        panic!("{html}")
    };
    assert!(
        head.contains("<title>Аниме осени 2025: список сериалов и фильмов</title>")
            && head.contains(
                r#"<link rel="canonical" href="https://neksa.example/anime/season/fall-2025">"#
            ),
        "{head}"
    );
    assert!(
        body.contains(&format!(
            r#"<a href="/anime/{}-pick-100">Тайтл {0}</a> — аниме-сериал, 12 серий, премьера: 4 октября 2025, оценка 8.0. slice_of_life</li>"#,
            t[0]
        )),
        "{body}"
    );
    assert!(body.contains(r#"<a href="/anime/genre/slice-of-life">"#));
    assert!(!html.contains("{{") && !html.contains("<b>"), "{html}");
    assert!(schema.contains("https://schema.org/BreadcrumbList") && schema.contains("Осень 2025"));

    let page = format!("/v1/public/pages/anime/{}", t[0]);
    let (_, _, title) = get(&app, &page, IP).await;
    for link in [
        r#"Жанры: <a href="/anime/genre/slice-of-life">slice_of_life</a>"#,
        r#"Сезон: <a href="/anime/season/fall-2025">Осень 2025</a>"#,
    ] {
        assert!(title.contains(link), "{link}: {title}");
    }
    let card = json(&app, &format!("/v1/public/titles/{}", t[0])).await;
    assert_eq!(card["title"]["season"]["slug"], "fall-2025");
    let (_, _, home) = get(&app, "/v1/public/pages/home", IP).await;
    assert!(
        home.contains(r#"<a href="/anime">Каталог аниме</a>"#),
        "{home}"
    );
    let (_, _, xml) = get(&app, "/v1/public/sitemap.xml", IP).await;
    for path in [
        "/anime",
        "/manga",
        "/anime/season/fall-2025",
        "/anime/genre/slice-of-life",
    ] {
        let loc = format!("<loc>https://neksa.example{path}</loc>");
        assert!(xml.contains(&loc), "{path}");
    }
}

#[sqlx::test]
async fn the_manga_section_disappears_with_the_switch(db: PgPool) {
    let (app, _) = stand(db).await;
    sqlx::query("update catalog.titles set media_type = 'manga', kind = 'manga'")
        .execute(&app.pool)
        .await
        .unwrap();
    let known = json(&app, "/v1/public/shelves?media=manga").await;
    assert_eq!(slugs(&known["genres"]), ["slice-of-life"]);
    assert_eq!(
        known["seasons"],
        Value::Array(vec![]),
        "у манги сезонов нет"
    );
    let genre = json(&app, "/v1/public/shelf?address=manga/genre/slice-of-life").await;
    assert_eq!(genre["title"], "slice_of_life: лучшая манга");
    app.providers.config().manga.set(false);
    for path in [
        "/v1/public/shelves?media=manga",
        "/v1/public/shelf?address=manga",
        "/v1/public/shelf?address=manga/genre/slice-of-life",
    ] {
        assert_eq!(get(&app, path, IP).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    let (_, _, xml) = get(&app, "/v1/public/sitemap.xml", IP).await;
    assert!(!xml.contains("/manga"));
}

/// Открытое расписание: вчера и шесть дней вперёд по московскому времени, эфир и озвучка, без хентая и того, что дальше недели.
#[sqlx::test]
async fn the_open_schedule_shows_the_week_of_the_whole_catalogue(db: PgPool) {
    let (app, t) = stand(db).await;
    let event = "insert into catalog.schedule_events(title_id,provider,kind,episode,at,precision)
         values($1,'shikimori',$2,$3,(date_trunc('day', now() at time zone 'Europe/Moscow') + $4 * interval '1 hour') at time zone 'Europe/Moscow',$5)";
    for (title, kind, episode, hours, precision) in [
        (t[0], "air_jp", 5, 24 + 18, "exact"),
        (t[0], "dub_ru", 4, -5, "exact"),
        (t[1], "air_jp", 1, 48, "day"),
        (t[2], "air_jp", 1, 24 * 8, "exact"),
        (t[13], "air_jp", 1, 24, "exact"),
    ] {
        sqlx::query(event)
            .bind(title)
            .bind(kind)
            .bind(episode)
            .bind(hours)
            .bind(precision)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    let week = json(&app, "/v1/public/schedule").await;
    let days = week["schedule"]["days"].as_array().unwrap();
    let count: Vec<usize> = days
        .iter()
        .map(|d| d["items"].as_array().unwrap().len())
        .collect();
    assert_eq!(count, [1, 0, 1, 1, 0, 0, 0, 0]);
    assert_eq!(days[2]["items"][0]["title"]["id"], t[0]);
    assert!(
        days[2]["items"][0]["status"].is_null(),
        "ничьего дневника здесь нет"
    );
    let intro = week["intro"].as_str().unwrap();
    assert!(
        intro.contains(": 2 серии в эфире Японии и 1 серия с русской озвучкой."),
        "{intro}"
    );
    assert_eq!(week["schedule"]["approximate"], true, "календарь не собран");

    let (_, _, html) = get(&app, "/v1/public/pages/shelf?address=anime/schedule", IP).await;
    for part in [
        r#"<link rel="canonical" href="https://neksa.example/anime/schedule">"#.to_owned(),
        format!(
            r#"<li>18:00 — <a href="/anime/{}-pick-100">Тайтл {0}</a>, серия 5</li>"#,
            t[0]
        ),
        ", серия 4, русская озвучка</li>".to_owned(),
        "<li>в течение дня — ".to_owned(),
        "https://schema.org/BreadcrumbList".to_owned(),
    ] {
        assert!(html.contains(&part), "{part}: {html}");
    }
    assert!(!html.contains(&format!("/anime/{}-", t[13])));
    let (_, _, xml) = get(&app, "/v1/public/sitemap.xml", IP).await;
    assert!(xml.contains("<loc>https://neksa.example/anime/schedule</loc>"));
}
