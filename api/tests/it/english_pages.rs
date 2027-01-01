//! Английские открытые страницы (`/en/…`, `docs/i18n-design.md`): те же ручки с `lang=en`, без единой русской буквы, и связь двух языков для поисковиков.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.
use super::editorial_rubrics::shelf;
use super::public_pages::get;
use crate::common::TestApp;
use axum::http::StatusCode;
use sqlx::PgPool;

const IP: &str = "198.51.100.44";
const SITE: &str = "https://neksa.example";

fn russian(text: &str) -> Option<String> {
    let at = text.find(|c: char| matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё'))?;
    Some(text[at..].chars().take(60).collect())
}

/// Открытая страница на языке; у английской проверяем, что русского в ней нет.
async fn page(app: &TestApp, path: &str, lang: &str) -> String {
    let mark = if path.contains('?') { '&' } else { '?' };
    let (status, _, body) = get(app, &format!("/v1/public/{path}{mark}lang={lang}"), IP).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    if lang == "en" {
        assert_eq!(russian(&body), None, "{path}: {body}");
    }
    body
}

/// Тринадцать тайтлов осени 2025: у всех русское описание, у первого есть и английское.
async fn stand(db: PgPool) -> (TestApp, Vec<i64>) {
    let titles = shelf(&db, "slice_of_life", 100..113, 8.0, 1000).await;
    for sql in [
        "update catalog.titles set aired_on = '2025-10-04', name_ru = 'Тайтл ' || id, description = repeat('Описание. ', 30)",
        "update catalog.genres set name_ru = 'Повседневность', name_en = 'Slice of Life' where code = 'slice_of_life'",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }
    sqlx::query("insert into catalog.title_texts (title_id, lang, name, description, credit, source) values ($1, 'en', 'English One', repeat('A story. ', 30), 'Viz', 'kitsu')")
        .bind(titles[0])
        .execute(&db)
        .await
        .unwrap();
    // как ещё называют первый: на английской странице русского варианта быть не должно
    sqlx::query("insert into catalog.title_names (title_id, name, kind) select $1, unnest(array['Первый тайтл', 'The First One', '最初']), 'synonym'")
        .bind(titles[0])
        .execute(&db)
        .await
        .unwrap();
    // франшиза из трёх частей: у неё своя страница
    sqlx::query(
        "with f as (insert into catalog.franchises default values returning id)
         insert into catalog.franchise_titles (title_id, franchise_id) select unnest($1::bigint[]), id from f",
    )
    .bind(&titles[..3])
    .execute(&db)
    .await
    .unwrap();
    let event = "insert into catalog.schedule_events(title_id,provider,kind,episode,at,precision)
         values($1,'shikimori',$2,$3,date_trunc('week', now() at time zone 'UTC') at time zone 'UTC' + interval '42 hours','exact')";
    for (kind, episode) in [("air_jp", 5), ("dub_ru", 4)] {
        sqlx::query(event)
            .bind(titles[0])
            .bind(kind)
            .bind(episode)
            .execute(&db)
            .await
            .unwrap();
    }
    // похожих хватает на страницу «Anime like …»
    sqlx::query("insert into catalog.title_similar (title_id, similar_id, rank) select $1, x, 0 from unnest($2::bigint[]) x")
        .bind(titles[0])
        .bind(&titles[3..11])
        .execute(&db)
        .await
        .unwrap();
    let app = TestApp::with_vars(db, &[("SITE_PUBLIC_URL", SITE)]).await;
    (app, titles)
}

#[sqlx::test]
async fn english_pages_have_no_russian_and_link_to_each_other(db: PgPool) {
    let (app, t) = stand(db).await;
    let franchise: i64 = sqlx::query_scalar("select max(id) from catalog.franchises")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    // всё, что читает сайт гостя
    for path in [
        format!("titles/{}", t[0]),
        format!("titles/{}", t[1]),
        format!("titles/{}/similar", t[0]),
        format!("titles/{}/answers", t[0]),
        format!("franchises/{franchise}"),
        "titles/popular".into(),
        "titles/search?q=english".into(),
        "shelves?media=anime".into(),
        "shelf?address=anime".into(),
        "shelf?address=anime/genre/slice-of-life".into(),
        "shelf?address=anime/season/fall-2025".into(),
        format!("shelf?address=anime/franchise/{franchise}"),
        format!("shelf?address=anime/like/{}", t[0]),
        "selection?media=anime&genres=slice-of-life".into(),
        "schedule".into(),
    ] {
        page(&app, &path, "en").await;
    }

    // и всё, что получают поисковики
    let title = page(&app, &format!("pages/anime/{}", t[0]), "en").await;
    for part in [
        "<title>English One (2025) – TV anime".to_owned(),
        format!(
            r#"<link rel="canonical" href="{SITE}/en/anime/{}-pick-100">"#,
            t[0]
        ),
        r#"<meta property="og:locale" content="en_US">"#.into(),
        "<p>Synopsis by Viz</p>".into(),
        "<p>Also known as: The First One · 最初</p>".into(),
        r#"<meta itemprop="alternateName" content="The First One">"#.into(),
        r#"<a href="/en/anime/genre/slice-of-life">Slice of Life</a>"#.into(),
        r#"<a href="/en/anime/season/fall-2025">Fall 2025</a>"#.into(),
        "<h2>The franchise in release order</h2>".into(),
        "<h2>Quick answers</h2><h3>How many episodes".into(),
        "<h3>Where do I start with “English One”?</h3><p>Right here: it is the first part of the main story.".into(),
        r#"itemprop="inLanguage" content="en""#.into(),
        r#"itemtype="https://schema.org/FAQPage"><div itemprop="mainEntity" itemscope itemtype="https://schema.org/Question"><meta itemprop="name" content="How many episodes"#.into(),
        format!(r#"<div itemprop="isPartOf" itemscope itemtype="https://schema.org/CreativeWorkSeries"><meta itemprop="name" content="English One"><link itemprop="url" href="{SITE}/en/anime/franchise/{franchise}-"#),
    ] {
        assert!(title.contains(&part), "{part}: {title}");
    }
    let genre = page(&app, "pages/shelf?address=anime/genre/slice-of-life", "en").await;
    assert!(
        genre.contains("<h1>Best Slice of Life anime</h1>"),
        "{genre}"
    );
    let season = page(&app, "pages/shelf?address=anime/season/fall-2025", "en").await;
    assert!(
        season.contains("<h1>Fall 2025 anime</h1><p>13 premieres</p>"),
        "{season}"
    );
    let order = page(
        &app,
        &format!("pages/shelf?address=anime/franchise/{franchise}"),
        "en",
    )
    .await;
    assert!(order.contains(": watch order</title>"), "{order}");
    assert!(
        order.contains(&format!(
            r#"itemtype="https://schema.org/ItemList"><meta itemprop="name" content="English One"><div itemprop="itemListElement" itemscope itemtype="https://schema.org/ListItem"><meta itemprop="position" content="1"><meta itemprop="name" content="English One"><link itemprop="url" href="{SITE}/en/anime/{}-"#,
            t[0]
        )),
        "{order}"
    );
    let like = page(
        &app,
        &format!("pages/shelf?address=anime/like/{}", t[0]),
        "en",
    )
    .await;
    assert!(
        like.contains("<h1>Anime like English One</h1><p>8 titles</p>")
            && like.contains("In common: Slice of Life</li>"),
        "{like}"
    );
    let week = page(&app, "pages/shelf?address=anime/schedule", "en").await;
    assert!(
        week.contains("<li>18:00 — ") && week.contains(", episode 5</li>"),
        "{week}"
    );
    assert!(!week.contains("episode 4"), "озвучка русская: {week}");
    let home = page(&app, "pages/home", "en").await;
    assert!(
        home.contains(&format!(r#"<link rel="canonical" href="{SITE}/en">"#))
            && home.contains("/og-en.jpg"),
        "{home}"
    );

    let russian_title = page(&app, &format!("pages/anime/{}", t[0]), "ru").await;
    assert!(
        russian_title.contains("<p>Другие названия: Первый тайтл · The First One · 最初</p>"),
        "{russian_title}"
    );

    assert!(
        russian_title.contains("<h2>Коротко о главном</h2><h3>«")
            && russian_title.contains("Порядок предварительный"),
        "{russian_title}"
    );

    // пара языков объявлена одинаково с обеих сторон
    for path in ["pages/home", "pages/shelf?address=anime"] {
        let suffix = if path.contains("anime") { "/anime" } else { "" };
        for lang in ["ru", "en"] {
            let html = page(&app, path, lang).await;
            assert!(
                html.contains(&format!(
                    r#"hreflang="en" href="{SITE}/en{suffix}"><link rel="alternate" hreflang="x-default" href="{SITE}/en{suffix}">"#
                )),
                "{path} {lang}: {html}"
            );
        }
    }
}

/// Без английского описания страница о вышедшем тайтле пуста: поисковикам её не отдаём и русская на неё не ссылается.
#[sqlx::test]
async fn a_title_without_an_english_synopsis_stays_out_of_english_search(db: PgPool) {
    let (app, t) = stand(db).await;
    // малоизвестные: у популярных страница открыта и без описания
    sqlx::query("update catalog.titles set release_status = 'released', members = 0")
        .execute(&app.pool)
        .await
        .unwrap();
    let both = page(&app, &format!("pages/anime/{}", t[0]), "ru").await;
    assert!(both.contains(r#"hreflang="en""#), "{both}");
    let alone = page(&app, &format!("pages/anime/{}", t[1]), "ru").await;
    assert!(
        !alone.contains("hreflang") && !alone.contains("noindex"),
        "{alone}"
    );
    let empty = page(&app, &format!("pages/anime/{}", t[1]), "en").await;
    assert!(
        empty.contains(r#"content="noindex, follow""#) && !empty.contains("hreflang"),
        "{empty}"
    );
    let map = page(&app, "sitemap.xml", "ru").await;
    for (path, listed) in [
        (format!("/anime/{}-pick-100", t[0]), true),
        (format!("/en/anime/{}-pick-100", t[0]), true),
        (format!("/anime/{}-pick-101", t[1]), true),
        (format!("/en/anime/{}-pick-101", t[1]), false),
        ("/en".into(), true),
        ("/en/anime/genre/slice-of-life".into(), true),
    ] {
        assert_eq!(
            map.contains(&format!("<loc>{SITE}{path}</loc>")),
            listed,
            "{path}"
        );
    }
}
