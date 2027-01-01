//! Страницы «Аниме, похожие на …» (`/anime/like/…`): JSON, HTML, ссылка с тайтла и карта сайта.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.
use super::catalog_shelves::{ids, json, stand};
use super::public_pages::get;
use crate::common::TestApp;
use axum::http::StatusCode;
use sqlx::PgPool;

const IP: &str = "198.51.100.19";

async fn similar(app: &TestApp, title: i64, list: &[i64]) {
    sqlx::query(
        "insert into catalog.title_similar (title_id, similar_id, rank)
         select $1, x.id, x.ord::smallint from unnest($2::bigint[]) with ordinality as x(id, ord)",
    )
    .bind(title)
    .bind(list)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn franchise(app: &TestApp, titles: &[i64]) {
    sqlx::query(
        "with f as (insert into catalog.franchises default values returning id)
         insert into catalog.franchise_titles (title_id, franchise_id) select unnest($1::bigint[]), id from f",
    )
    .bind(titles)
    .execute(&app.pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn a_popular_title_has_a_page_of_similar_ones(db: PgPool) {
    let (app, t) = stand(db).await;
    // своя франшиза — t[1]; у чужой два тайтла, остаётся тот, что выше в списке; t[13] — хентай
    franchise(&app, &t[0..2]).await;
    franchise(&app, &t[7..9]).await;
    let list = [t[1], t[13], t[2], t[3], t[4], t[5], t[6], t[8], t[7]];
    similar(&app, t[0], &list).await;
    // пять похожих — ещё не страница
    similar(&app, t[9], &t[2..7]).await;

    let slug = format!("{}-pick-100", t[0]);
    let page = json(
        &app,
        &format!("/v1/public/shelf?address=anime/like/{}-old-name", t[0]),
    )
    .await;
    assert_eq!(page["slug"], slug.as_str());
    assert_eq!(
        page["title"],
        format!("Аниме, похожие на «Тайтл {}»", t[0]).as_str()
    );
    assert_eq!(ids(&page), [t[2], t[3], t[4], t[5], t[6], t[8]]);
    assert_eq!(page["caption"], "6 тайтлов");
    assert_eq!(
        page["answers"][1]["answer"],
        "Чаще всего совпадают жанры: slice_of_life."
    );
    for lost in [
        format!("anime/like/{}", t[9]),
        // тот же номер в чужом разделе
        format!("manga/like/{}", t[0]),
        "anime/like/words".into(),
    ] {
        let path = format!("/v1/public/shelf?address={lost}");
        assert_eq!(
            get(&app, &path, IP).await.0,
            StatusCode::NOT_FOUND,
            "{lost}"
        );
    }

    let (_, _, html) = get(
        &app,
        &format!("/v1/public/pages/shelf?address=anime/like/{}", t[0]),
        IP,
    )
    .await;
    for part in [
        format!(r#"<link rel="canonical" href="https://neksa.example/anime/like/{slug}">"#),
        "<h2>Коротко о главном</h2><h3>Что посмотреть, если понравилось".into(),
        "оценка 8.0. Общее: slice_of_life</li>".into(),
        "https://schema.org/ItemList".into(),
    ] {
        assert!(html.contains(&part), "{part}: {html}");
    }

    // со страницы тайтла туда ведёт ссылка, а без страницы её нет
    let with = json(&app, &format!("/v1/public/titles/{}/similar", t[0])).await;
    assert_eq!(with["page"], slug.as_str());
    let without = json(&app, &format!("/v1/public/titles/{}/similar", t[9])).await;
    assert!(without["page"].is_null());
    let (_, _, title) = get(&app, &format!("/v1/public/pages/anime/{}", t[0]), IP).await;
    assert!(
        title.contains(&format!(
            r#"<a href="/anime/like/{slug}">Аниме, похожие на"#
        )),
        "{title}"
    );
    let (_, _, xml) = get(&app, "/v1/public/sitemap.xml", IP).await;
    for path in ["/anime/like/", "/en/anime/like/"] {
        assert!(
            xml.contains(&format!("<loc>https://neksa.example{path}{slug}</loc>")),
            "{path}: {xml}"
        );
    }
    assert!(!xml.contains(&format!("/like/{}-", t[9])));
}
