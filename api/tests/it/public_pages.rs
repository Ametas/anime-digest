//! Публичные страницы тайтлов без входа (W22): только каталог и только из базы, HTML для оболочки сайта, карта сайта, лимит по IP.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::catalog::franchise_link;
use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use common::{
    TestApp,
    shiki::{Fixture, MockShiki},
};
use sqlx::PgPool;
use tower::ServiceExt;

/// Запрос без сессии и токена; ответ — статус, `Cache-Control` и тело как текст.
pub(crate) async fn get(app: &TestApp, path: &str, ip: &str) -> (StatusCode, String, String) {
    let req = Request::builder()
        .method(Method::GET)
        .uri(path)
        .header("host", "anime.example.com")
        .header("x-forwarded-for", ip)
        .body(Body::empty())
        .unwrap();
    let res = app.router.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let cache = res
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, cache, String::from_utf8_lossy(&bytes).to_string())
}

/// Все файлы карты сайта подряд: по адресам из `/sitemap.xml`, как их проходит поисковик (в API их переводит Caddy).
pub(crate) async fn sitemap(app: &TestApp, ip: &str) -> String {
    let (status, _, index) = get(app, "/v1/public/sitemap.xml", ip).await;
    assert_eq!(status, StatusCode::OK, "{index}");
    assert!(
        index.contains("<sitemapindex") && index.ends_with("</sitemapindex>"),
        "{index}"
    );
    let mut all = String::new();
    for entry in index.split("<loc>").skip(1) {
        let (url, _) = entry.split_once("</loc>").unwrap();
        let name = url.split_once("/sitemap-").unwrap().1;
        let (section, number) = name
            .strip_suffix(".xml")
            .and_then(|n| n.split_once('-'))
            .unwrap();
        let path = format!("/v1/public/sitemap/{section}/{number}");
        let (status, _, xml) = get(app, &path, ip).await;
        assert_eq!(status, StatusCode::OK, "{path}: {xml}");
        assert!(xml.contains("<urlset") && xml.contains("<url>"), "{xml}");
        all.push_str(&xml);
    }
    all
}

#[sqlx::test]
async fn guests_read_the_catalog_title_page_without_personal_data(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("SITE_PUBLIC_URL", "https://neksa.example")]).await;
    let main = app
        .seed(&Fixture::new(
            9253,
            "Steins;Gate",
            "Врата Штейна",
            "released",
        ))
        .await;
    let zero = app
        .seed(&Fixture::new(
            30484,
            "Steins;Gate 0",
            "Врата Штейна 0",
            "released",
        ))
        .await;
    let hidden = app
        .seed(&Fixture::new(77, "Hidden One", "Скрытый", "released").genre(12, "Hentai", "Хентай"))
        .await;
    sqlx::query("update catalog.titles set description = $2, members = 0 where id = $1")
        .bind(main)
        .bind("Окабэ <b>учёный</b> и {{ httpInclude \"/v1/me\" }} микроволновка.")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update catalog.titles set description = repeat('Описание. ', 20) where id = $1")
        .bind(zero)
        .execute(&app.pool)
        .await
        .unwrap();
    let mut tx = app.pool.begin().await.unwrap();
    let fid = franchise_link::link(&mut tx, "shikimori", "sg", &[main, zero])
        .await
        .unwrap()
        .expect("франшиза");
    tx.commit().await.unwrap();

    // карточка: без входа, без записи дневника, общие кеши могут хранить
    let (status, cache, body) =
        get(&app, &format!("/v1/public/titles/{main}"), "198.51.100.1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(cache.contains("public"), "{cache}");
    let card: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(card["title"]["slug"], "steins-gate");
    assert!(card["entry"].is_null());
    // хентай не открывается и публично
    assert_eq!(
        get(&app, &format!("/v1/public/titles/{hidden}"), "198.51.100.1")
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    // франшиза без отметок дневника
    let (status, _, body) = get(
        &app,
        &format!("/v1/public/franchises/{fid}?main_only=false"),
        "198.51.100.1",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let f: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(f["titles"].as_array().unwrap().len(), 2);

    // HTML для оболочки: заголовок, канонический адрес, экранированное описание (и фигурные скобки — не шаблон Caddy), ссылки на франшизу
    let (status, _, html) = get(
        &app,
        &format!("/v1/public/pages/anime/{main}"),
        "198.51.100.1",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let parts: Vec<&str> = html.split("<!--body-->").collect();
    let [head, body, schema] = parts[..] else {
        panic!("три части: {html}")
    };
    assert!(
        head.contains("<title>Врата Штейна")
            && head.contains(&format!(
                r#"<link rel="canonical" href="https://neksa.example/anime/{main}-steins-gate"><meta property="og:url""#
            )),
        "{head}"
    );
    assert!(
        schema.starts_with(r#"<div hidden itemscope itemtype="https://schema.org/TVSeries">"#)
            && schema.contains(r#"<meta itemprop="name" content="Врата Штейна">"#)
            && !schema.contains("{{")
            && !schema.contains("Rating"),
        "{schema}"
    );
    // описание в пару слов: страница открыта людям, а поисковикам ни её, ни строки в карте сайта
    assert!(head.contains(r#"content="noindex, follow""#), "{head}");
    assert!(body.contains("<h1>Врата Штейна</h1>"), "{body}");
    assert!(
        body.contains("&lt;b&gt;учёный&lt;/b&gt;")
            && !body.contains("{{")
            && body.contains("&#123;&#123;"),
        "{body}"
    );
    assert!(
        body.contains(&format!(r#"<a href="/anime/{zero}-steins-gate-0">"#)),
        "{body}"
    );
    // стоит тайтлу оказаться среди популярных, и та же короткая страница открыта поиску
    sqlx::query("update catalog.titles set members = 500 where id = $1")
        .bind(main)
        .execute(&app.pool)
        .await
        .unwrap();
    let (status, _, popular) = get(
        &TestApp::with_vars(
            app.pool.clone(),
            &[("SITE_PUBLIC_URL", "https://neksa.example")],
        )
        .await,
        &format!("/v1/public/pages/anime/{main}"),
        "198.51.100.1",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!popular.contains("noindex"), "{popular}");
    sqlx::query("update catalog.titles set members = 0 where id = $1")
        .bind(main)
        .execute(&app.pool)
        .await
        .unwrap();
    // нет тайтла — пустой ответ (Caddy отдаст 404)
    let (status, _, empty) = get(
        &app,
        &format!("/v1/public/pages/anime/{hidden}"),
        "198.51.100.1",
    )
    .await;
    assert_eq!((status, empty.as_str()), (StatusCode::OK, ""));

    // карта сайта: абсолютные адреса видимых тайтлов
    let xml = sitemap(&app, "198.51.100.1").await;
    for path in ["anime/2", "anime/0", "manga/1"] {
        let path = format!("/v1/public/sitemap/{path}");
        let (status, _, _) = get(&app, &path, "198.51.100.1").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    assert!(
        xml.contains(&format!(
            "<loc>https://neksa.example/anime/{zero}-steins-gate-0</loc>"
        )),
        "{xml}"
    );
    assert!(
        xml.contains("<loc>https://neksa.example/</loc>")
            && !xml.contains(&format!("/anime/{main}-")),
        "{xml}"
    );
    let (_, _, home) = get(&app, "/v1/public/pages/home", "198.51.100.1").await;
    assert!(
        home.starts_with("<meta property=\"og:site_name\" content=\"Neksa\">")
            && home.contains(r#"<link rel="canonical" href="https://neksa.example/">"#)
            && home.contains(&format!(r#"<a href="/anime/{main}-steins-gate">"#))
            && home.contains("https://schema.org/WebSite")
            && !home.contains(&format!("/anime/{hidden}")),
        "{home}"
    );
    assert!(
        !xml.contains(&format!("/anime/{hidden}")),
        "хентай не попадает в карту"
    );

    // популярное для главной: видимые тайтлы, хентая нет; тарифы витрины без входа
    let (status, _, body) = get(&app, "/v1/public/titles/popular", "198.51.100.1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let ids: Vec<i64> = serde_json::from_str::<serde_json::Value>(&body).unwrap()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_i64().unwrap())
        .collect();
    assert!(ids.contains(&main) && !ids.contains(&hidden), "{ids:?}");
    let (status, _, body) = get(&app, "/v1/public/plans", "198.51.100.1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let plans: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        plans.as_array().unwrap().iter().any(|p| p["code"] == "pro"),
        "{plans}"
    );

    // вид сайта для страницы входа: тот же выбор администратора
    let (status, _, body) = get(&app, "/v1/public/appearance", "198.51.100.1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let look: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        (&look["holiday"], &look["fx"]),
        (&"auto".into(), &true.into())
    );

    // источники данных: только включённые, с адресом
    let (status, _, body) = get(&app, "/v1/public/sources", "198.51.100.1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let sources: serde_json::Value = serde_json::from_str(&body).unwrap();
    let codes: Vec<&str> = sources
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["code"].as_str().unwrap())
        .collect();
    assert!(
        codes.contains(&"shikimori") && !codes.contains(&"mangaupdates"),
        "{sources}"
    );
    assert_eq!(sources[0]["url"], "https://shikimori.io", "{sources}");

    // поиск без входа: по базе, со slug для ссылки на страницу, хентая нет; слишком короткий запрос — 400
    let (status, _, body) = get(
        &app,
        "/v1/public/titles/search?q=%D0%B2%D1%80%D0%B0%D1%82%D0%B0",
        "198.51.100.2",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let found: serde_json::Value = serde_json::from_str(&body).unwrap();
    let found = found["items"].as_array().unwrap();
    assert!(
        found
            .iter()
            .any(|i| i["id"] == main && i["slug"].as_str().is_some_and(|s| !s.is_empty())),
        "{found:?}"
    );
    let (_, _, body) = get(&app, "/v1/public/titles/search?q=hidden", "198.51.100.2").await;
    assert!(!body.contains(&format!("\"id\":{hidden}")), "{body}");
    assert_eq!(
        get(&app, "/v1/public/titles/search?q=a", "198.51.100.2")
            .await
            .0,
        StatusCode::BAD_REQUEST
    );

    // личные ручки без входа по-прежнему закрыты
    assert_eq!(
        get(&app, &format!("/v1/catalog/titles/{main}"), "198.51.100.1")
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test]
async fn one_address_is_rate_limited_and_others_are_not(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RATE_LIMIT_PUBLIC_PER_MIN", "3")]).await;
    let id = app
        .seed(&Fixture::new(1, "Monster", "Монстр", "released"))
        .await;
    let path = format!("/v1/public/titles/{id}");
    // лимит считается по календарным минутам: на границе счётчик обнулился бы посреди проверки
    let left = 60 - chrono::Utc::now().timestamp().rem_euclid(60);
    if left <= 5 {
        tokio::time::sleep(std::time::Duration::from_secs(left as u64)).await;
    }
    for _ in 0..3 {
        assert_eq!(get(&app, &path, "203.0.113.9").await.0, StatusCode::OK);
    }
    assert_eq!(
        get(&app, &path, "203.0.113.9").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        get(&app, &path, "203.0.113.10").await.0,
        StatusCode::OK,
        "соседний адрес не страдает"
    );
}

#[sqlx::test]
async fn manga_has_its_own_public_pages_while_it_is_switched_on(pool: PgPool) {
    const IP: &str = "198.51.100.7";
    let mock = MockShiki::start().await;
    let app = crate::manga_recommend::ready(&pool, &mock).await;
    let id = |name: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(
                "select id from catalog.titles where name_ru = $1 and media_type = 'manga'",
            )
            .bind(name)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let (berserk, like) = (id("Берсерк").await, id("Клеймор").await);
    let anime: i64 = sqlx::query_scalar("select id from catalog.titles where media_type = 'anime'")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query("update catalog.titles set name_orig = 'Berserk', chapters_total = 382, volumes_total = 41 where id = $1")
        .bind(berserk)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("update catalog.titles set name_orig = 'Claymore' where id = $1")
        .bind(like)
        .execute(&pool)
        .await
        .unwrap();

    // без описания страницы нет в карте сайта
    sqlx::query("update catalog.titles set description = repeat('Описание. ', 20)")
        .execute(&pool)
        .await
        .unwrap();

    let card = format!("/v1/public/titles/{berserk}");
    let (status, _, body) = get(&app, &card, IP).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let page = format!("/v1/public/pages/manga/{berserk}");
    let (_, _, html) = get(&app, &page, IP).await;
    for part in [
        "<title>Берсерк (1989) — манга, 382 главы</title>".to_string(),
        format!(r#"<link rel="canonical" href="/manga/{berserk}-berserk">"#),
        r#"<meta property="og:type" content="book">"#.into(),
        "<li>Глав: 382</li><li>Томов: 41</li>".into(),
        format!(r#"<h2>Нравится тем же читателям</h2><ul><li><a href="/manga/{like}-claymore">"#),
    ] {
        assert!(html.contains(&part), "нет {part}: {html}");
    }
    assert!(
        !html.contains("Серий") && !html.contains("/anime/"),
        "{html}"
    );
    // у тайтла один адрес: чужой раздел — «нет такой страницы», незнакомый — ошибка
    for path in [
        format!("/v1/public/pages/anime/{berserk}"),
        format!("/v1/public/pages/manga/{anime}"),
    ] {
        assert_eq!(get(&app, &path, IP).await.2, "", "{path}");
    }
    let (status, _, _) = get(&app, &format!("/v1/public/pages/novel/{berserk}"), IP).await;
    assert!(status.is_client_error(), "{status}");
    let xml = sitemap(&app, IP).await;
    assert!(xml.contains(&format!(
        "<loc>https://anime.example.com/manga/{berserk}-berserk</loc>"
    )));
    assert!(xml.contains(&format!("/anime/{anime}")));

    // выключили в админке — страниц нет сразу, без ожидания кеша; аниме на месте
    app.providers.config().manga.set(false);
    assert_eq!(get(&app, &card, IP).await.0, StatusCode::NOT_FOUND);
    assert_eq!(get(&app, &page, IP).await.2, "");
    let (_, _, similar) = get(&app, &format!("{card}/similar"), IP).await;
    assert!(!similar.contains("Клеймор"), "{similar}");
    let xml = sitemap(&app, IP).await;
    assert!(!xml.contains("/manga/") && xml.contains("/anime/"), "{xml}");
}

/// IndexNow: уходят только страницы для поиска, один раз; изменилось видимое — снова; отказ поисковика ничего не отмечает.
#[sqlx::test]
async fn search_engines_hear_about_new_and_changed_pages_once(pool: PgPool) {
    use anime_api::jobs::index_now::IndexNow;
    use common::mock::{Mock, Reply};
    let app = TestApp::new(pool).await;
    let mock = Mock::start().await;
    mock.on(
        "/indexnow",
        vec![Reply::status(429), Reply::status(202), Reply::status(200)],
    );
    let full = app
        .seed(&Fixture::new(1, "Monster", "Монстр", "released"))
        .await;
    let empty = app
        .seed(&Fixture::new(2, "Empty", "Пустой", "released"))
        .await;
    sqlx::query("update catalog.titles set description = repeat('Описание. ', 20) where id = $1")
        .bind(full)
        .execute(&app.pool)
        .await
        .unwrap();
    // тайтлы малоизвестные: у популярного пустая страница ушла бы в поиск на обоих языках
    sqlx::query("update catalog.titles set members = 0")
        .execute(&app.pool)
        .await
        .unwrap();
    let job = IndexNow {
        site: "https://neksa.example".into(),
        endpoint: format!("{}/indexnow", mock.url),
    };
    let urls = |n: usize| -> Vec<String> {
        let sent: serde_json::Value = serde_json::from_str(&mock.seen()[n].body).unwrap();
        serde_json::from_value(sent["urlList"].clone()).unwrap()
    };
    let site = |path: &str| format!("https://neksa.example{path}");
    assert!(job.run(&app.pool, true).await.is_err());
    job.run(&app.pool, true).await.unwrap();
    let first = urls(1);
    assert_eq!(first[0], site(&format!("/anime/{full}-monster")));
    // не только тайтлы: главная, полки и расписание, на обоих языках
    for path in ["/", "/en", "/anime", "/en/manga", "/anime/schedule"] {
        assert!(first.contains(&site(path)), "{path}: {first:?}");
    }
    assert!(!first.iter().any(|u| u.contains(&format!("/anime/{empty}"))));
    assert_eq!(job.run(&app.pool, true).await.unwrap(), 0, "уже сообщили");
    // служебное обновление страницу не меняет
    sqlx::query("update catalog.titles set updated_at = now() + interval '1 day'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(job.run(&app.pool, true).await.unwrap(), 0);
    sqlx::query("update catalog.titles set name_ru = 'Чудовище' where id = $1")
        .bind(full)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(job.run(&app.pool, true).await.unwrap(), 1);
    // появилось английское описание — у тайтла стало две страницы
    sqlx::query("insert into catalog.title_texts (title_id, lang, description, source) values ($1, 'en', repeat('A story. ', 30), 'kitsu')")
        .bind(full)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(job.run(&app.pool, true).await.unwrap(), 1);
    assert_eq!(
        urls(3),
        [
            site(&format!("/anime/{full}-monster")),
            site(&format!("/en/anime/{full}-monster"))
        ]
    );

    let sent: serde_json::Value = serde_json::from_str(&mock.seen()[1].body).unwrap();
    assert_eq!(sent["host"], "neksa.example");
    // тот же ключ открыто лежит на сайте
    let (status, _, key) = get(&app, "/v1/public/indexnow.txt", "198.51.100.1").await;
    assert_eq!(
        (status, sent["key"].as_str()),
        (StatusCode::OK, Some(key.as_str()))
    );
    assert_eq!(key.len(), 32);
    assert_eq!(sent["keyLocation"], "https://neksa.example/indexnow.txt");
}
