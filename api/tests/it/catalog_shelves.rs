//! Открытые полки каталога: сезоны, жанры и разделы — JSON для сайта, HTML для поисковиков, ссылки с тайтла и карта сайта.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.
use super::editorial_rubrics::shelf;
use super::public_pages::get;
use crate::common::{TOK_DIARY, TestApp};
use axum::http::StatusCode;
use serde_json::Value;
use sqlx::PgPool;

const IP: &str = "198.51.100.9";

pub async fn json(app: &TestApp, path: &str) -> Value {
    let (status, _, body) = get(app, path, IP).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    serde_json::from_str(&body).unwrap()
}

fn slugs(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap();
    list.iter().map(|s| s["slug"].as_str().unwrap()).collect()
}

pub fn ids(shelf: &Value) -> Vec<i64> {
    let list = shelf["items"].as_array().unwrap();
    list.iter()
        .map(|i| i["title"]["id"].as_i64().unwrap())
        .collect()
}

/// Тринадцать драм осени 2025 и один хентай среди них.
pub async fn stand(db: PgPool) -> (TestApp, Vec<i64>) {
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
    assert_eq!((list.len(), &genre["total"]), (11, &11.into()));
    assert_eq!(genre["title"], "slice_of_life: лучшее аниме");

    let season = json(&app, "/v1/public/shelf?address=anime/season/fall-2025").await;
    assert_eq!(season["title"], "Аниме осени 2025");
    assert_eq!(season["caption"], "11 премьер");
    assert_eq!(genre["caption"], "11 тайтлов", "от франшизы — один");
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
    sqlx::query("insert into catalog.title_names (title_id, name, kind) select id, 'Берсерк', 'main' from catalog.titles")
        .execute(&app.pool)
        .await
        .unwrap();
    let found = async |media: &str| {
        json(
            &app,
            &format!("/v1/public/titles/search?q=%D0%B1%D0%B5%D1%80%D1%81%D0%B5%D1%80%D0%BA&media={media}"),
        )
        .await["items"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!((found("manga").await, found("anime").await), (13, 0));
    app.providers.config().manga.set(false);
    for path in [
        "/v1/public/titles/search?q=%D0%B1%D0%B5%D1%80%D1%81%D0%B5%D1%80%D0%BA&media=manga",
        "/v1/public/shelves?media=manga",
        "/v1/public/shelf?address=manga",
        "/v1/public/shelf?address=manga/genre/slice-of-life",
    ] {
        assert_eq!(get(&app, path, IP).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    let (_, _, xml) = get(&app, "/v1/public/sitemap.xml", IP).await;
    assert!(!xml.contains("/manga"));
}

/// Открытое расписание: неделя с понедельника по московскому времени, эфир и озвучка, без хентая; соседние недели — по дате, дальние закрыты.
#[sqlx::test]
async fn the_open_schedule_shows_the_week_of_the_whole_catalogue(db: PgPool) {
    let (app, t) = stand(db).await;
    let event = "insert into catalog.schedule_events(title_id,provider,kind,episode,at,precision)
         values($1,'shikimori',$2,$3,(date_trunc('week', now() at time zone 'Europe/Moscow') + $4 * interval '1 hour') at time zone 'Europe/Moscow',$5)";
    for (title, kind, episode, hours, precision) in [
        (t[0], "air_jp", 5, 24 + 18, "exact"),
        (t[0], "dub_ru", 4, 5, "exact"),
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
    assert_eq!(count, [1, 1, 1, 0, 0, 0, 0]);
    assert_eq!(days[1]["items"][0]["title"]["id"], t[0]);
    assert!(
        days[1]["items"][0]["status"].is_null(),
        "ничьего дневника здесь нет"
    );
    let next = async |days: i64| {
        let day = chrono::Utc::now() + chrono::Duration::hours(3) + chrono::Duration::days(days);
        let path = format!("/v1/public/schedule?from={}", day.date_naive());
        get(&app, &path, IP).await
    };
    let (status, _, body) = next(7).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains(&format!("\"id\":{}", t[2])),
        "следующая неделя: {body}"
    );
    assert_eq!(next(365).await.0, StatusCode::BAD_REQUEST);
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

/// Порядок просмотра: основная история отдельно от побочного, по номеру из любого адреса; из двух частей страницы нет.
#[sqlx::test]
async fn a_franchise_page_tells_the_watch_order(db: PgPool) {
    let (app, t) = stand(db).await;
    for (sql, id) in [
        (
            "update catalog.titles set aired_on = '2013-04-07', name_ru = 'Титаны' where id = $1",
            t[0],
        ),
        (
            "update catalog.titles set aired_on = '2017-04-01', name_ru = 'Титаны 2', release_status = 'ongoing' where id = $1",
            t[1],
        ),
        (
            "update catalog.titles set aired_on = '2013-12-09', kind = 'ova', episodes_total = 3 where id = $1",
            t[2],
        ),
        (
            "update catalog.titles set kind = 'music' where id = $1",
            t[3],
        ),
    ] {
        sqlx::query(sql).bind(id).execute(&app.pool).await.unwrap();
    }
    let link = "with f as (insert into catalog.franchises default values returning id)
         insert into catalog.franchise_titles (title_id, franchise_id, side_story)
         select x, id, case when x = $2 then true when x = $3 then null else false end from f, unnest($1::bigint[]) x returning franchise_id";
    let franchise = async |ids: &[i64]| -> i64 {
        sqlx::query_scalar(link)
            .bind(ids)
            .bind(t[2])
            .bind(t[13])
            .fetch_one(&app.pool)
            .await
            .unwrap()
    };
    // третья часть второй франшизы — хентай: видимых две
    let (big, small) = (franchise(&t[0..4]).await, franchise(&t[11..14]).await);

    let real = format!("{big}-pick-100");
    let page = json(
        &app,
        &format!("/v1/public/shelf?address=anime/franchise/{big}-old-name"),
    )
    .await;
    assert_eq!(
        (&page["slug"], &page["title"]),
        (&real.as_str().into(), &"Титаны".into())
    );
    assert_eq!(ids(&page), [t[0], t[2], t[1]], "по выходу, без клипа");
    let sides: Vec<bool> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["side"].as_bool().unwrap())
        .collect();
    assert_eq!(sides, [false, true, false]);
    assert_eq!(
        page["caption"],
        "порядок просмотра: 2 части, 24 серии, 10 часов"
    );
    assert_eq!(page["approximate"], false);
    for lost in [format!("{small}"), "999999".into(), "words".into()] {
        let path = format!("/v1/public/shelf?address=anime/franchise/{lost}");
        assert_eq!(
            get(&app, &path, IP).await.0,
            StatusCode::NOT_FOUND,
            "{lost}"
        );
    }

    let (_, _, html) = get(
        &app,
        &format!("/v1/public/pages/shelf?address=anime/franchise/{big}-x"),
        IP,
    )
    .await;
    let (main, side) = html
        .split_once("<h2>Спецвыпуски и побочные истории</h2>")
        .expect("два списка");
    assert!(
        html.contains(&format!(
            r#"<link rel="canonical" href="https://neksa.example/anime/franchise/{real}">"#
        )) && main.contains("<h2>Основная история</h2><ol>")
            && side.contains("Тайтл"),
        "{html}"
    );
    assert!(
        main.contains("<h3>В каком порядке смотреть «Титаны» и с чего начать?</h3><p>Начните с части «Титаны» (2013), дальше «Титаны 2» (2017).</p>")
            && html.contains("https://schema.org/FAQPage"),
        "{html}"
    );
    let (_, _, title) = get(&app, &format!("/v1/public/pages/anime/{}", t[0]), IP).await;
    assert!(title.contains(&format!(
        r#"<a href="/anime/franchise/{real}">Титаны: порядок просмотра</a>"#
    )));
    let view = json(&app, &format!("/v1/public/franchises/{big}")).await;
    assert_eq!(view["page"], real.as_str());
    assert!(json(&app, &format!("/v1/public/franchises/{small}")).await["page"].is_null());
    let (_, _, xml) = get(&app, "/v1/public/sitemap.xml", IP).await;
    assert!(xml.contains(&format!(
        "<loc>https://neksa.example/anime/franchise/{real}</loc>"
    )));

    // самая известная часть у источника побочная: это другая история той же франшизы, дополнением она не становится
    for sql in [
        "update catalog.franchise_titles set side_story = true where title_id = $1",
        "update catalog.titles set members = 900000 where id = $1",
    ] {
        sqlx::query(sql)
            .bind(t[1])
            .execute(&app.pool)
            .await
            .unwrap();
    }
    let path = format!("/v1/public/shelf?address=anime/franchise/{big}&lang=en");
    let many = json(&app, &path).await;
    assert_eq!(many["items"][2]["side"], false);
    let text = many["answers"][0]["answer"].as_str().unwrap();
    assert!(text.contains("several separate stories"), "{text}");
}

/// Подборка: жанры вместе, период выхода; один сезон в ней тот же, что на своей странице, а чужие условия не принимаются.
#[sqlx::test]
async fn guests_pick_titles_by_genres_and_a_release_period(db: PgPool) {
    let (app, t) = stand(db).await;
    sqlx::query(
        "with g as (insert into catalog.genres (code, name_ru) values ('drama', 'Драма') returning id)
         insert into catalog.title_genres (title_id, genre_id) select x, g.id from g, unnest($1::bigint[]) x",
    )
    .bind(&t[..12])
    .execute(&app.pool)
    .await
    .unwrap();
    for (id, day) in [
        (t[0], "2025-12-28"),
        (t[1], "2020-01-01"),
        (t[2], "2020-07-10"),
    ] {
        sqlx::query("update catalog.titles set aired_on = $2::date where id = $1")
            .bind(id)
            .bind(day)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    // тринадцатая драма: только этот жанр, поэтому вместе с повседневностью её нет
    sqlx::query("delete from catalog.title_genres x using catalog.genres g where g.id = x.genre_id and g.code = 'slice_of_life' and x.title_id = $1")
        .bind(t[11])
        .execute(&app.pool)
        .await
        .unwrap();
    let pick = async |query: &str| json(&app, &format!("/v1/public/selection?{query}")).await;

    let known = json(&app, "/v1/public/shelves?media=anime").await;
    assert_eq!(
        known["years"],
        serde_json::json!({"from": 2020, "to": 2025})
    );
    assert_eq!(known["genres"][0]["group"], "genre");

    let both = pick("genres=slice-of-life,drama").await;
    assert_eq!(both["caption"], "11 тайтлов");
    assert!(!ids(&both).contains(&t[11]) && !ids(&both).contains(&t[12]));

    let fall = json(&app, "/v1/public/shelf?address=anime/season/fall-2025").await;
    assert_eq!(
        ids(&fall),
        ids(&pick("period=2025-10..2025-12").await),
        "28 декабря — уже зима"
    );
    assert_eq!(
        ids(&pick("genres=drama&period=2020-01..2020-12").await),
        [t[2], t[1]],
        "известен только год — он в периоде целиком"
    );
    assert_eq!(ids(&pick("period=2020-01..2020-06").await), [] as [i64; 0]);
    // продолжение списка начинается там, где кончился уже показанный
    let tail = pick("genres=slice-of-life,drama&offset=9").await;
    assert_eq!(ids(&tail), ids(&both)[9..]);
    assert_eq!(tail["total"], 11);
    let all = pick("").await;
    let root = json(&app, "/v1/public/shelf?address=anime").await;
    assert_eq!((ids(&all), &all["total"]), (ids(&root), &root["total"]));
    for bad in [
        "genres=nope",
        "genres=a,b,c,d,e,f,g",
        "period=2020",
        "offset=-1",
        "offset=7000",
        "period=2021-01..2020-01",
    ] {
        let path = format!("/v1/public/selection?{bad}");
        assert_eq!(
            get(&app, &path, IP).await.0,
            StatusCode::BAD_REQUEST,
            "{bad}"
        );
    }
}

/// Каталог вошедшего: тот же список, что у гостя, и статус у тайтлов из дневника; гостю личная ручка закрыта, а в его ответе статусов нет.
#[sqlx::test]
async fn the_catalogue_of_a_user_marks_the_titles_of_the_diary(db: PgPool) {
    let (app, t) = stand(db).await;
    let user = 7001;
    let body = serde_json::json!({"title_id": t[3], "status": "watching"});
    let made = app
        .post("/v1/me/diary/entries", TOK_DIARY, user, body)
        .await;
    assert_eq!(made.status, StatusCode::CREATED);
    let path = "/v1/catalog/selection?genres=slice-of-life&offset=1";
    let own = app.get(path, TOK_DIARY, user).await;
    assert_eq!(own.status, StatusCode::OK);
    let open = json(&app, "/v1/public/selection?genres=slice-of-life&offset=1").await;
    assert_eq!(ids(&own.body), ids(&open));
    for item in own.body["items"].as_array().unwrap() {
        let mine = item["title"]["id"] == t[3];
        assert_eq!(item["status"] == "watching", mine, "{item}");
    }
    assert!(!open.to_string().contains("\"status\""));
    assert_eq!(get(&app, path, IP).await.0, StatusCode::UNAUTHORIZED);
    let bad = app
        .get("/v1/catalog/selection?genres=nope", TOK_DIARY, user)
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}
